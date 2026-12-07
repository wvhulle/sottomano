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
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    login_session_presence::logind_session_facts::{
        GreeterProgram, LeaderName, SessionIdentity, SessionIdleness, SessionInfo,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use super::{LoginRowInput, LoginSessionReadings};
use crate::group_indicators::{
    node_tree::{
        BusLink, IndicatorState, Liveness, NodeAction, NodeFeed, NodePlace, NodeStateMessage,
        NodeValue, PanelItem, PanelNode,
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
    sections.push(Section::new(
        SectionTitle::captioned(
            "Login session tracked by logind",
            "logind tracks this login and every process started from it.",
        ),
        dictionary_table(login_entries),
    ));
    sections.push(Section::new(
        SectionTitle::captioned(
            "Processes belonging to this login",
            "Everything launched in this login lives in one systemd scope.",
        ),
        dictionary_table(process_entries),
    ));
    sections
}

pub struct LoginRow {
    pub session: SubscribedSnapshot<SessionInfo>,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum LoginMessage {
    Session(Box<SnapshotDelivery<SessionInfo>>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for LoginMessage {
    fn from(message: NodeStateMessage) -> Self {
        LoginMessage::State(message)
    }
}

impl LoginRow {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(LOGIN_NAME)
    }

    pub fn sections(&self, readings: &LoginSessionReadings) -> Vec<Section> {
        readings
            .identity
            .sections_described_by(login_manager_sections)
            .into_iter()
            .chain(self.session.sections_described_by(session_info_sections))
            .collect()
    }

    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, LoginMessage> {
        IconGlyph::from(Phosphor::SignIn(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    pub fn value_view<'node>(
        &self,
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
}

impl PanelNode for LoginRow {
    type Message = LoginMessage;
    type Input<'input> = LoginRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: LoginRowInput<'node>,
    ) -> Element<'node, LoginMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config, input.readings))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, input.readings))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.readings),
        }
    }

    fn update(
        &mut self,
        message: LoginMessage,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<LoginMessage> {
        match message {
            LoginMessage::Session(delivery) => {
                self.session.receive(*delivery, clock);
                NodeAction::None
            }
            LoginMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message)
            }
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<LoginMessage> {
        match self.state.liveness() {
            Liveness::Open => NodeFeed::on_bus::<SessionInfo, _>(
                &self.system_bus,
                |bus, ()| bus,
                |delivery| LoginMessage::Session(Box::new(delivery)),
            )
            .subscription(),
            Liveness::Pinned | Liveness::Watched | Liveness::Closed => Subscription::none(),
        }
    }
}
