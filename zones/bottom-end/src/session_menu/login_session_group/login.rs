use std::{iter::once, sync::Arc};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
    NodeStateMessage, NodeValue, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    login_session_presence::logind_session_facts::{
        GreeterProgram, LeaderName, SessionGreeter, SessionIdentity, SessionIdentitySource,
        SessionIdleness, SessionInfo, SessionInfoSource, SessionProcesses,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

pub(super) const LOGIN_NAME: &str = "Login";

fn login_manager_section(identity: &SessionIdentity) -> SectionBody {
    SectionBody {
        caption: Caption::Captioned(
            "The login manager that checked your password and started this session.".into(),
        ),
        content: SectionContent::Table(dictionary_table([
            LabeledValue::new("Logged in through", identity.login_manager.clone()),
            LabeledValue::new(
                "Wiki",
                ValueCell::BrandedLink {
                    label: "Display manager".to_owned(),
                    url: "https://wiki.archlinux.org/title/Display_manager".to_owned(),
                    glyph: SimpleIcon::ArchLinux.into(),
                },
            ),
        ])),
    }
}

fn session_info_section(session_info: &SessionInfo) -> SectionBody {
    let idle_entry = match session_info.idleness {
        SessionIdleness::IdleSince(idle_at) => Some(LabeledValue::new(
            "Idle since",
            ValueCell::Time {
                at: idle_at,
                format: LocalizedTimeFormat::TimeOfDay,
            },
        )),
        SessionIdleness::Active => None,
    };
    SectionBody {
        caption: Caption::Captioned(
            "logind tracks this login and every process started from it.".into(),
        ),
        content: SectionContent::Table(dictionary_table(
            [
                LabeledValue::new("Session number", session_info.id.clone()),
                LabeledValue::new("State", session_info.state.clone()),
                LabeledValue::new(
                    "Logged in",
                    ValueCell::Time {
                        at: session_info.since,
                        format: LocalizedTimeFormat::DateAndTime,
                    },
                ),
            ]
            .into_iter()
            .chain(idle_entry),
        )),
    }
}

fn session_greeter_section(session_greeter: &SessionGreeter) -> SectionBody {
    let GreeterProgram::Identified(greeter_name) = &session_greeter.greeter else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no greeter ran before this session".into()),
        };
    };
    SectionBody {
        caption: Caption::Captioned(
            "Drew the password prompt in its own short session, closed once you logged in.".into(),
        ),
        content: SectionContent::Table(dictionary_table([LabeledValue::new(
            "Greeter",
            greeter_name.clone(),
        )])),
    }
}

fn session_processes_section(session_processes: &SessionProcesses) -> SectionBody {
    let leader_entry = match &session_processes.leader_name {
        LeaderName::Named(leader_name) => {
            Some(LabeledValue::new("Started by", leader_name.clone()))
        }
        LeaderName::Unreadable => None,
    };
    SectionBody {
        caption: Caption::Captioned(
            "Everything launched in this login lives in one systemd scope.".into(),
        ),
        content: SectionContent::Table(dictionary_table(leader_entry.into_iter().chain([
            LabeledValue::new("Starter process id", session_processes.leader.to_string()),
            LabeledValue::new("Processes kept in", session_processes.scope.clone()),
        ]))),
    }
}

pub struct LoginRow {
    pub session: LatestSourceValue<SessionInfoSource>,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum LoginMessage {
    Session(Box<Result<Arc<SessionInfo>, <SessionInfoSource as Source>::SourceError>>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for LoginMessage {
    fn from(message: NodeStateMessage) -> Self {
        LoginMessage::State(message)
    }
}

impl PanelNode for LoginRow {
    type Message = LoginMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<SessionIdentitySource>;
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
            session_identity: &'node LatestSourceValue<SessionIdentitySource>,
        ) -> Element<'node, LoginMessage> {
            NodeValue::from(session_identity).view(config, |identity| {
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
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<LoginMessage> {
        match message {
            LoginMessage::Session(delivery) => {
                self.session.receive_pushed(*delivery);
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
                .subscription(|system_bus| pushed_subscription(SessionInfoSource { system_bus }))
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
        let session_identity = from_parent;
        self.gestures(config, from_parent).hover_card(
            once(session_identity.section(login_manager_section))
                .chain(once(
                    self.session
                        .titled_section("Login screen", |session_value| {
                            session_greeter_section(&SessionGreeter::from(session_value))
                        }),
                ))
                .chain(once(self.session.section(session_info_section)))
                .chain(once(self.session.titled_section(
                    "Session processes",
                    |session_value| {
                        session_processes_section(&SessionProcesses::from(session_value))
                    },
                ))),
        )
    }
}
