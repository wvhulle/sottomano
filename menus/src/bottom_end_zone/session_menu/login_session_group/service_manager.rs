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
    SnapshotFetch,
    system_protocol_clients::dbus_desktop_buses::SessionBus,
    systemd_units_journal::{SystemdTimestamp, user_service_manager::UserServiceManager},
};
use sottomano_toml_config::Config;

use super::LoginSessionReadings;
use crate::group_indicators::{
    node_tree::{
        BusLink, HoverCarded, IndicatorState, Liveness, NodeAction, NodeCard, NodePlace,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, PlacedReading,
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
    ServiceManager(SnapshotFetch<UserServiceManager>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ServiceManagerMessage {
    fn from(message: NodeStateMessage) -> Self {
        ServiceManagerMessage::State(message)
    }
}

impl ServiceManagerRow {}

impl PanelNode for ServiceManagerRow {
    type Message = ServiceManagerMessage;
    type Input<'input> = PlacedReading<'input, LoginSessionReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, LoginSessionReadings>,
    ) -> Element<'node, ServiceManagerMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node LoginSessionReadings,
        ) -> Element<'node, ServiceManagerMessage> {
            NodeValue::from(&readings.identity).view(config, |_| Space::new().into())
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, ServiceManagerMessage> {
            IconGlyph::from(Phosphor::GearSix(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading),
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
            Liveness::Open => self
                .session_bus
                .snapshot_subscription::<UserServiceManager>(|bus| bus)
                .map(ServiceManagerMessage::ServiceManager),
            Liveness::Pinned | Liveness::Watched | Liveness::Closed => Subscription::none(),
        }
    }
}

impl HoverCarded for ServiceManagerRow {
    type CardInput<'input> = PlacedReading<'input, LoginSessionReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(SERVICE_MANAGER_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            readings
                .identity
                .sections_described_by(|_| service_manager_sections())
                .into_iter()
                .chain(
                    self.service_manager
                        .sections_described_by(user_service_manager_sections),
                )
                .collect()
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
