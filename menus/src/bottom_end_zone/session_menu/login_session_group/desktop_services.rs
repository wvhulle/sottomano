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
    systemd_units_journal::{SystemdTimestamp, graphical_session_target::GraphicalSessionTarget},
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

pub(super) const DESKTOP_SERVICES_NAME: &str = "Desktop services";

fn desktop_services_sections() -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            "Services that need the desktop",
            "The panel, notifications and other services that need a running compositor.",
        ),
        dictionary_table([LabeledValue::new("Started by", "systemd --user")]),
    )]
}

fn graphical_session_target_sections(
    graphical_session_target: &GraphicalSessionTarget,
) -> Vec<Section> {
    let mut entries = vec![LabeledValue::new(
        "State",
        graphical_session_target.state.clone(),
    )];
    if let SystemdTimestamp::At(at) = graphical_session_target.reached_at {
        entries.push(LabeledValue::new(
            "Ready since",
            ValueCell::Time {
                at,
                format: LocalizedTimeFormat::DateAndTime,
            },
        ));
    }
    vec![Section::new(
        SectionTitle::captioned(
            "Target state",
            "graphical-session.target is reached once the compositor is ready for services.",
        ),
        dictionary_table(entries),
    )]
}

pub struct DesktopServicesRow {
    pub graphical_target: SubscribedSnapshot<GraphicalSessionTarget>,
    pub state: IndicatorState,
    pub session_bus: BusLink<SessionBus>,
}

#[derive(Debug, Clone)]
pub enum DesktopServicesMessage {
    GraphicalTarget(SnapshotDelivery<GraphicalSessionTarget>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for DesktopServicesMessage {
    fn from(message: NodeStateMessage) -> Self {
        DesktopServicesMessage::State(message)
    }
}

impl DesktopServicesRow {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(DESKTOP_SERVICES_NAME)
    }

    pub fn sections(&self, readings: &LoginSessionReadings) -> Vec<Section> {
        readings
            .identity
            .sections_described_by(|_| desktop_services_sections())
            .into_iter()
            .chain(
                self.graphical_target
                    .sections_described_by(graphical_session_target_sections),
            )
            .collect()
    }

    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, DesktopServicesMessage> {
        IconGlyph::from(Phosphor::ListChecks(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    pub fn value_view<'node>(
        &self,
        config: &'node Config,
        readings: &'node LoginSessionReadings,
    ) -> Element<'node, DesktopServicesMessage> {
        NodeValue::from(&readings.identity).view(config, |_| Space::new().into())
    }
}

impl PanelNode for DesktopServicesRow {
    type Message = DesktopServicesMessage;
    type Input<'input> = LoginRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: LoginRowInput<'node>,
    ) -> Element<'node, DesktopServicesMessage> {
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
        message: DesktopServicesMessage,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<DesktopServicesMessage> {
        match message {
            DesktopServicesMessage::GraphicalTarget(delivery) => {
                self.graphical_target.receive(delivery, clock);
                NodeAction::None
            }
            DesktopServicesMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.state.update(message)
            }
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<DesktopServicesMessage> {
        match self.state.liveness() {
            Liveness::Open => NodeFeed::on_bus::<GraphicalSessionTarget, _>(
                &self.session_bus,
                |bus, ()| bus,
                DesktopServicesMessage::GraphicalTarget,
            )
            .subscription(),
            Liveness::Pinned | Liveness::Watched | Liveness::Closed => Subscription::none(),
        }
    }
}
