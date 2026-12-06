use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::network_connectivity::bluez_bluetooth::{
    AdapterPower, BluetoothAdapter,
};

use super::{
    BluetoothAdapterNode, BluetoothAdaptersGroup, BluetoothInteraction,
    adapter_radio_row::power_description,
};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
        toggle_control::SwitchPosition,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};
pub struct AdapterPowerSwitch<'view> {
    pub adapter: &'view BluetoothAdapter,
}

impl AdapterPowerSwitch<'_> {
    #[must_use]
    pub fn press_does(&self) -> &'static str {
        match self.adapter.power {
            AdapterPower::On(_) | AdapterPower::SwitchingOn => "turn this Bluetooth adapter off",
            AdapterPower::Off | AdapterPower::SwitchingOff => "turn this Bluetooth adapter on",
        }
    }
}

impl From<&AdapterPower> for SwitchPosition {
    fn from(adapter_power: &AdapterPower) -> Self {
        match adapter_power {
            AdapterPower::On(_) | AdapterPower::SwitchingOn => SwitchPosition::On,
            AdapterPower::Off | AdapterPower::SwitchingOff => SwitchPosition::Off,
        }
    }
}

impl<'view> AdapterPowerSwitch<'view> {
    #[must_use]
    pub fn indicator(self) -> GroupIndicator<'view> {
        let state = match self.adapter.power {
            AdapterPower::SwitchingOn | AdapterPower::SwitchingOff => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
            AdapterPower::Off => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
            AdapterPower::On(_) => StatusLook::default(),
        };
        GroupIndicator::glyph_only("Bluetooth power", Phosphor::Power(Weight::Regular).into())
            .with_status_look(state)
            .with_readout(IndicatorReadout {
                label: ReadoutLabel::Labeled(power_description(&self.adapter.power).to_owned()),
                gauge: ReadoutGauge::Ungauged,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    #[must_use]
    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Status",
            dictionary_table([
                LabeledValue::new("Adapter", self.adapter.controller_name.as_str()),
                LabeledValue::new("Power", power_description(&self.adapter.power)),
            ]),
        )]
    }
}

impl BluetoothAdaptersGroup {
    pub(super) fn adapter_power_row<'view>(
        &'view self,
        adapter: &'view BluetoothAdapter,
    ) -> GroupIndicator<'view> {
        let power_switch = AdapterPowerSwitch { adapter };
        let power_press_does = power_switch.press_does();
        power_switch
            .indicator()
            .on_switch_press(
                &adapter.power,
                power_press_does,
                BluetoothInteraction::ToggleAdapterPower(adapter.object_path.clone()),
            )
            .with_hover_card(Box::new(move |_| {
                self.bluetooth
                    .hover_card_with(AdapterPowerSwitch { adapter }.hover_card())
            }))
    }
}

pub struct AdapterPowerRow<'model> {
    pub group: BluetoothAdapterNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for AdapterPowerRow<'model> {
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
