use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, dictionary_table, hover_card_source_delivery::HoverCard,
        },
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    SnapshotFetch,
    login_session_presence::logind_session_facts::{
        GreeterProgram, LeaderName, SessionIdentity, SessionIdleness, SessionInfo,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use super::LoginSessionReadings;
use crate::group_indicators::{
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub(super) const LOGIN_NAME: &str = "Login";

fn login_manager_sections(identity: &SessionIdentity) -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            "Login manager that let you in",
            "The login manager that checked your password and started this session.",
        ),
        dictionary_table([
            LabeledValue::new("Logged in through", identity.login_manager.clone()),
            LabeledValue::new(
                "Wiki",
                ValueCell::BrandedLink {
                    label: "Display manager".to_owned(),
                    url: "https://wiki.archlinux.org/title/Display_manager".to_owned(),
                    glyph: SimpleIcon::ArchLinux.into(),
                },
            ),
        ]),
    )]
}

fn session_info_sections(session_info: &SessionInfo) -> Vec<Section> {
    let mut login_entries = vec![
        LabeledValue::new("Session number", session_info.id.clone()),
        LabeledValue::new("State", session_info.state.clone()),
        LabeledValue::new(
            "Logged in",
            ValueCell::Time {
                at: session_info.since,
                format: LocalizedTimeFormat::DateAndTime,
            },
        ),
    ];
    if let SessionIdleness::IdleSince(idle_at) = session_info.idleness {
        login_entries.push(LabeledValue::new(
            "Idle since",
            ValueCell::Time {
                at: idle_at,
                format: LocalizedTimeFormat::TimeOfDay,
            },
        ));
    }
    let mut process_entries = Vec::new();
    if let LeaderName::Named(leader_name) = &session_info.leader_name {
        process_entries.push(LabeledValue::new("Started by", leader_name.clone()));
    }
    process_entries.push(LabeledValue::new(
        "Starter process id",
        session_info.leader.to_string(),
    ));
    process_entries.push(LabeledValue::new(
        "Processes kept in",
        session_info.scope.clone(),
    ));
    let mut sections = Vec::new();
    if let GreeterProgram::Identified(greeter_name) = &session_info.greeter {
        sections.push(Section::new(
            SectionTitle::captioned(
                "Login screen shown before this session",
                "Drew the password prompt in its own short session, closed once you logged in.",
            ),
            dictionary_table([LabeledValue::new("Greeter", greeter_name.clone())]),
        ));
    }
    if !login_entries.is_empty() {
        sections.push(Section::new(
            SectionTitle::captioned(
                "Login session tracked by logind",
                "logind tracks this login and every process started from it.",
            ),
            dictionary_table(login_entries),
        ));
    }
    if !process_entries.is_empty() {
        sections.push(Section::new(
            SectionTitle::captioned(
                "Processes belonging to this login",
                "Everything launched in this login lives in one systemd scope.",
            ),
            dictionary_table(process_entries),
        ));
    }
    sections
}

pub struct LoginRow {
    pub session: SubscribedSnapshot<SessionInfo>,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum LoginMessage {
    Session(Box<SnapshotFetch<SessionInfo>>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for LoginMessage {
    fn from(message: NodeStateMessage) -> Self {
        LoginMessage::State(message)
    }
}

impl LoginRow {}

impl PanelNode for LoginRow {
    type Message = LoginMessage;
    type FromParent<'parent> = &'parent LoginSessionReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, LoginMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node LoginSessionReadings,
        ) -> Element<'node, LoginMessage> {
            NodeValue::from(&readings.identity).view(config, |identity| {
                if identity.login_manager.is_empty() {
                    Space::new().into()
                } else {
                    panel_text(&config.theme.font, identity.login_manager.clone()).into()
                }
            })
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, LoginMessage> {
            IconGlyph::from(Phosphor::SignIn(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: LoginMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<LoginMessage> {
        match message {
            LoginMessage::Session(delivery) => {
                self.session.receive(*delivery, clock);
                NodeAction::None
            }
            LoginMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<LoginMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Open => self
                .system_bus
                .snapshot_subscription::<SessionInfo>(|bus| bus)
                .map(|delivery| LoginMessage::Session(Box::new(delivery))),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}

impl CardedNode for LoginRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(LOGIN_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent;
        let sections: Vec<Section> = {
            readings
                .identity
                .sections_described_by(login_manager_sections)
                .into_iter()
                .chain(self.session.sections_described_by(session_info_sections))
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
