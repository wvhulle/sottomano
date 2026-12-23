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
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    login_session_presence::logind_session_facts::SessionIdentitySource,
    system_protocol_clients::dbus_desktop_buses::SessionBus,
    systemd_units_journal::{
        SystemdTimestamp,
        user_service_manager::{UserServiceManager, UserServiceManagerSource},
    },
};
use sottomano_toml_config::Config;

pub(super) const SERVICE_MANAGER_NAME: &str = "Service manager";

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

pub struct ServiceManagerRow {
    pub service_manager: LatestSourceValue<UserServiceManagerSource>,
    pub state: IndicatorState,
    pub session_bus: BusLink<SessionBus>,
}

#[derive(Debug, Clone)]
pub enum ServiceManagerMessage {
    ServiceManager(
        Result<Arc<UserServiceManager>, <UserServiceManagerSource as Source>::SourceError>,
    ),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ServiceManagerMessage {
    fn from(message: NodeStateMessage) -> Self {
        ServiceManagerMessage::State(message)
    }
}

impl PanelNode for ServiceManagerRow {
    type Message = ServiceManagerMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<SessionIdentitySource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ServiceManagerMessage> {
        fn value_view<'node>(
            config: &'node Config,
            session_identity: &'node LatestSourceValue<SessionIdentitySource>,
        ) -> Element<'node, ServiceManagerMessage> {
            NodeValue::from(session_identity).view(config, |_| Space::new().into())
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, ServiceManagerMessage> {
            IconGlyph::from(Phosphor::GearSix(Weight::Regular))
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
        message: ServiceManagerMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ServiceManagerMessage> {
        match message {
            ServiceManagerMessage::ServiceManager(delivery) => {
                self.service_manager.receive_pushed(delivery);
                NodeAction::None
            }
            ServiceManagerMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<ServiceManagerMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Open => self
                .session_bus
                .subscription(|session_bus| {
                    pushed_subscription(UserServiceManagerSource { session_bus })
                })
                .map(ServiceManagerMessage::ServiceManager),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}

impl CardedNode for ServiceManagerRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(SERVICE_MANAGER_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let session_identity = from_parent;
        let sections: Vec<Section> = {
            once(session_identity.section(|_| service_manager_section()))
                .chain(once(
                    self.service_manager.section(user_service_manager_section),
                ))
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
