use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_keys::login_session_indicators::LoginSessionIndicatorKey,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::{
    Source,
    login_session_presence::logind_session_facts::{
        GreeterProgram, LeaderName, SessionGreeter, SessionIdentity, SessionIdentitySource,
        SessionIdleness, SessionInfo, SessionInfoSource, SessionProcesses,
    },
};
use sottomano_toml_config::Config;

use super::{LoginSessionGroup, LoginSessionInput, LoginSessionReading};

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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoginIndicatorSection {
    LoginManager,
    LoginScreen,
    Session,
    SessionProcesses,
}

pub struct LoginIndicator {
    pub state: ChildState,
    pub session: LatestSourceValue<SessionInfoSource>,
    pub sections: BTreeMap<LoginIndicatorSection, SectionNode<LoginIndicator>>,
}

impl Default for LoginIndicator {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            session: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    LoginIndicatorSection::LoginManager,
                    SectionNode::<LoginIndicator>::listed(
                        SessionIdentitySource::NAME,
                        |_node, input, _config, _clock| {
                            input.identity.section(login_manager_section)
                        },
                    ),
                ),
                (
                    LoginIndicatorSection::LoginScreen,
                    SectionNode::<LoginIndicator>::listed(
                        "Login screen",
                        |node, _input, _config, _clock| {
                            node.session.titled_section("Login screen", |session| {
                                session_greeter_section(&SessionGreeter::from(session))
                            })
                        },
                    ),
                ),
                (
                    LoginIndicatorSection::Session,
                    SectionNode::<LoginIndicator>::listed(
                        SessionInfoSource::NAME,
                        |node, _input, _config, _clock| node.session.section(session_info_section),
                    ),
                ),
                (
                    LoginIndicatorSection::SessionProcesses,
                    SectionNode::<LoginIndicator>::listed(
                        "Session processes",
                        |node, _input, _config, _clock| {
                            node.session.titled_section("Session processes", |session| {
                                session_processes_section(&SessionProcesses::from(session))
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for LoginIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        LoginSessionIndicatorKey::Login.fmt(formatter)
    }
}

impl Index<LoginIndicatorSection> for LoginIndicator {
    type Output = SectionNode<LoginIndicator>;

    fn index(&self, section: LoginIndicatorSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for LoginIndicator {
    type ChildKey = LoginIndicatorSection;
    type Child = SectionNode<LoginIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = LoginSessionInput<'parent>;
    type Message = LoginSessionReading;

    fn child_keys(&self) -> impl Iterator<Item = LoginIndicatorSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LoginSessionGroup> for LoginIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: LoginSessionInput<'_>, _clock: Clock) -> Presence {
        input.identity_presence()
    }

    fn icon<'node>(
        &'node self,
        _input: LoginSessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, LoginSessionReading> {
        IconGlyph::from(Phosphor::SignIn(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: LoginSessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, LoginSessionReading> {
        ControlledValue::Uncontrolled(NodeValue::from(input.identity).view(config, |identity| {
            if identity.login_manager.is_empty() {
                Space::new().into()
            } else {
                panel_text(&config.theme.font, identity.login_manager.clone()).into()
            }
        }))
    }

    fn update(
        &mut self,
        message: LoginSessionReading,
        _input: LoginSessionInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<LoginSessionReading>> {
        if let LoginSessionReading::Session(delivery) = message {
            self.session.receive(*delivery, clock);
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        input: LoginSessionInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<LoginSessionReading> {
        match liveness {
            Liveness::Open => input
                .system_bus
                .subscription(|system_bus| source_subscription(SessionInfoSource { system_bus }))
                .map(|delivery| LoginSessionReading::Session(Box::new(delivery))),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}
