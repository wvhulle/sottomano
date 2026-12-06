use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionWidget, dictionary_table, hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
};
use sottomano_system_readings::{
    gamepad_controller_input::{
        evdev_gamepad_devices::{GamepadTransport, InputRoute, PhysicalGamepadLink},
        steam_input_facts::{RadioReading, SteamInputFacts},
    },
    steam_client_files::steam_log_lines::controller_log_lines::RadioSignalSample,
};

use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        gaming_menu::gamepad_group::ControllerGroupNode, menu_routing::PanelMenusMessage,
    },
};

const STRONG_SIGNAL_DBM: i16 = -60;
const MEDIUM_SIGNAL_DBM: i16 = -75;

pub struct SteamRadioIndicator {
    pub signal: RadioSignalSample,
}

impl SteamRadioIndicator {
    fn hover_card(&self) -> Vec<Section> {
        vec![
            Section::new(
                "Radio link to the Puck",
                dictionary_table([
                    LabeledValue::new("Signal", format!("{} dBm", self.signal.rssi_dbm)),
                    LabeledValue::new("Channel", self.signal.channel.to_string()),
                ]),
            ),
            Section::new(
                "Measured by Steam",
                SectionWidget::paragraph(
                    "Read from the link reports in Steam's controller log.".to_owned(),
                ),
            ),
        ]
    }

    pub fn indicator<'indicator>(self) -> GroupIndicator<'indicator> {
        let glyph = if self.signal.rssi_dbm >= STRONG_SIGNAL_DBM {
            Phosphor::CellSignalHigh(Weight::Regular)
        } else if self.signal.rssi_dbm >= MEDIUM_SIGNAL_DBM {
            Phosphor::CellSignalMedium(Weight::Regular)
        } else {
            Phosphor::CellSignalLow(Weight::Regular)
        };
        GroupIndicator::glyph_only("Controller radio", glyph.into())
            .with_readout(IndicatorReadout {
                label: ReadoutLabel::Labeled(format!("{} dBm", self.signal.rssi_dbm)),
                gauge: ReadoutGauge::Ungauged,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }
}

impl SteamRadioIndicator {
    pub(super) fn radio_rows<'view>(link: &PhysicalGamepadLink) -> Vec<GroupIndicator<'view>> {
        if matches!(link.transport, GamepadTransport::Bluetooth { .. }) {
            return Vec::new();
        }
        let InputRoute::SteamInput(SteamInputFacts {
            radio: RadioReading::Measured(signal),
            ..
        }) = link.input_route
        else {
            return Vec::new();
        };
        vec![SteamRadioIndicator { signal }.indicator()]
    }
}

pub struct SteamRadioRow<'model> {
    pub group: ControllerGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for SteamRadioRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
