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
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    system_protocol_clients::dbus_desktop_buses::SessionBus,
    systemd_units_journal::{SystemdTimestamp, user_service_manager::UserServiceManager},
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

pub(super) const SERVICE_MANAGER_NAME: &str = "Service manager";

fn service_manager_sections() -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            "Per-user service manager",
            "Starts and supervises your services, the compositor included.",
        ),
        dictionary_table([
            LabeledValue::new("Service manager", "systemd --user"),
            LabeledValue::new(
                "Wiki",
                ValueCell::BrandedLink {
                    label: "systemd/User".to_owned(),
                    url: "https://wiki.archlinux.org/title/Systemd/User".to_owned(),
                    glyph: SimpleIcon::ArchLinux.into(),
                },
            ),
        ]),
    )]
}

fn user_service_manager_sections(user_service_manager: &UserServiceManager) -> Vec<Section> {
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
    vec![Section::new(
        SectionTitle::captioned(
            "Status",
            "One instance per user; it outlives this login and stops at your last logout.",
        ),
        dictionary_table(entries),
    )]
}

pub struct ServiceManagerRow {
    pub service_manager: SubscribedSnapshot<UserServiceManager>,
    pub state: IndicatorState,
    pub session_bus: BusLink<SessionBus>,
}

#[derive(Debug, Clone)]
pub enum ServiceManagerMessage {
    ServiceManager(SnapshotDelivery<UserServiceManager>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ServiceManagerMessage {
    fn from(message: NodeStateMessage) -> Self {
        ServiceManagerMessage::State(message)
    }
}

impl ServiceManagerRow {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(SERVICE_MANAGER_NAME)
    }

    pub fn sections(&self, readings: &LoginSessionReadings) -> Vec<Section> {
        readings
            .identity
            .sections_described_by(|_| service_manager_sections())
            .into_iter()
            .chain(
                self.service_manager
                    .sections_described_by(user_service_manager_sections),
            )
            .collect()
    }

    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, ServiceManagerMessage> {
        IconGlyph::from(Phosphor::GearSix(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    pub fn value_view<'node>(
        &self,
        config: &'node Config,
        readings: &'node LoginSessionReadings,
    ) -> Element<'node, ServiceManagerMessage> {
        NodeValue::from(&readings.identity).view(config, |_| Space::new().into())
    }
}

impl PanelNode for ServiceManagerRow {
    type Message = ServiceManagerMessage;
    type Input<'input> = LoginRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: LoginRowInput<'node>,
    ) -> Element<'node, ServiceManagerMessage> {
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
        message: ServiceManagerMessage,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ServiceManagerMessage> {
        match message {
            ServiceManagerMessage::ServiceManager(delivery) => {
                self.service_manager.receive(delivery, clock);
                NodeAction::None
            }
            ServiceManagerMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.state.update(message)
            }
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<ServiceManagerMessage> {
        match self.state.liveness() {
            Liveness::Open => NodeFeed::on_bus::<UserServiceManager, _>(
                &self.session_bus,
                |bus, ()| bus,
                ServiceManagerMessage::ServiceManager,
            )
            .subscription(),
            Liveness::Pinned | Liveness::Watched | Liveness::Closed => Subscription::none(),
        }
    }
}
