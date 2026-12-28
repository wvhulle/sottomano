use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, Presence, SectionNode,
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
};
use sottomano_system_readings::{
    Source,
    login_session_presence::logind_session_facts::SessionIdentitySource,
    systemd_units_journal::{
        SystemdTimestamp,
        user_service_manager::{UserServiceManager, UserServiceManagerSource},
    },
};
use sottomano_toml_config::Config;

use super::{LoginSessionGroup, LoginSessionInput, LoginSessionReading};

fn service_manager_section() -> SectionBody {
    SectionBody {
        caption: Caption::Captioned(
            "Starts and supervises your services, the compositor included.".into(),
        ),
        content: SectionContent::Table(dictionary_table([
            LabeledValue::new("Service manager", "systemd --user"),
            LabeledValue::new(
                "Wiki",
                ValueCell::BrandedLink {
                    label: "systemd/User".to_owned(),
                    url: "https://wiki.archlinux.org/title/Systemd/User".to_owned(),
                    glyph: SimpleIcon::ArchLinux.into(),
                },
            ),
        ])),
    }
}

fn user_service_manager_section(user_service_manager: &UserServiceManager) -> SectionBody {
    let mut entries = vec![
        LabeledValue::new("systemd version", user_service_manager.version.clone()),
        LabeledValue::new("State", user_service_manager.state.clone()),
    ];
    if let SystemdTimestamp::At(at) = user_service_manager.started_at {
        entries.push(LabeledValue::new(
            "Running since",
            ValueCell::Time {
                at,
                format: LocalizedTimeFormat::DateAndTime,
            },
        ));
    }
    SectionBody {
        caption: Caption::Captioned(
            "One instance per user; it outlives this login and stops at your last logout.".into(),
        ),
        content: SectionContent::Table(dictionary_table(entries)),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ServiceManagerIndicatorSection {
    Supervisor,
    UserInstance,
}

pub struct ServiceManagerIndicator {
    pub state: ChildState,
    pub service_manager: LatestSourceValue<UserServiceManagerSource>,
    pub sections: BTreeMap<ServiceManagerIndicatorSection, SectionNode<ServiceManagerIndicator>>,
}

impl Default for ServiceManagerIndicator {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            service_manager: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    ServiceManagerIndicatorSection::Supervisor,
                    SectionNode::<ServiceManagerIndicator>::listed(
                        SessionIdentitySource::NAME,
                        |_node, input, _config, _clock| {
                            input
                                .identity
                                .section(|_identity| service_manager_section())
                        },
                    ),
                ),
                (
                    ServiceManagerIndicatorSection::UserInstance,
                    SectionNode::<ServiceManagerIndicator>::listed(
                        UserServiceManagerSource::NAME,
                        |node, _input, _config, _clock| {
                            node.service_manager.section(user_service_manager_section)
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for ServiceManagerIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        LoginSessionIndicatorKey::ServiceManager.fmt(formatter)
    }
}

impl Index<ServiceManagerIndicatorSection> for ServiceManagerIndicator {
    type Output = SectionNode<ServiceManagerIndicator>;

    fn index(&self, section: ServiceManagerIndicatorSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ServiceManagerIndicator {
    type ChildKey = ServiceManagerIndicatorSection;
    type Child = SectionNode<ServiceManagerIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = LoginSessionInput<'parent>;
    type Message = LoginSessionReading;

    fn child_keys(&self) -> impl Iterator<Item = ServiceManagerIndicatorSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LoginSessionGroup> for ServiceManagerIndicator {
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
        IconGlyph::from(Phosphor::GearSix(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn update(
        &mut self,
        message: LoginSessionReading,
        _input: LoginSessionInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<LoginSessionReading>> {
        if let LoginSessionReading::ServiceManager(delivery) = message {
            self.service_manager.receive(delivery, clock);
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
                .session_bus
                .subscription(|session_bus| {
                    source_subscription(UserServiceManagerSource { session_bus })
                })
                .map(LoginSessionReading::ServiceManager),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}
