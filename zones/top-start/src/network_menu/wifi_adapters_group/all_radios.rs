use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, ChildEvent, ChildState, GestureResponse, IndexedIndicator, IndicatorNode,
        IndicatorState, NodeAction, PowerGlyph, PressStates, SectionNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_wifi_radio;
use sottomano_system_readings::network_connectivity::network_manager_proxies::RadioPower;
use sottomano_toml_config::Config;

use super::wifi_adapter::{WifiAdapterGroup, WifiAdapterInput, WifiIndicatorMessage};
use crate::network_menu::discovery_freshness::DiscoveryFreshness;

pub struct AllWifiRadios;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AllWifiRadiosSection {
    RadioPower,
}

pub fn all_wifi_radios_indicator()
-> IndexedIndicator<AllWifiRadios, AllWifiRadiosSection, SwitchPosition, WifiAdapterGroup> {
    IndexedIndicator {
        node: AllWifiRadios,
        sections: BTreeMap::from([(
            AllWifiRadiosSection::RadioPower,
            SectionNode::<AllWifiRadios, WifiAdapterGroup>::listed(
                "Radio power",
                |_node, input, _config, _clock| {
                    input.discovery.section(|_| {
                        SectionBody::from(dictionary_table([LabeledValue::new(
                            "All Wi-Fi radios",
                            input.radio_power.label(),
                        )]))
                    })
                },
            ),
        )]),
        press_states: PressStates::switched(
            |_node, input| PressOffer::Offered(SwitchPosition::from(input.radio_power)),
            SwitchPressTexts {
                turns_on: "turn all Wi-Fi radios on",
                turns_off: "turn all Wi-Fi radios off",
            },
            |_node, position, _input, _config| GestureResponse::Switches {
                position,
                message: WifiIndicatorMessage::AllRadiosToggled,
            },
        ),
    }
}

impl Display for AllWifiRadios {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("All Wi-Fi radios")
    }
}

impl IndicatorNode<WifiAdapterGroup> for AllWifiRadios {
    fn icon<'node>(
        &'node self,
        input: WifiAdapterInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, WifiIndicatorMessage> {
        let glyph = match input.radio_power {
            RadioPower::On => Phosphor::WifiHigh(Weight::Regular),
            RadioPower::Off => Phosphor::WifiSlash(Weight::Regular),
        };
        status_glyph(
            glyph.into(),
            StatusLook::from(SwitchPosition::from(input.radio_power)),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: WifiAdapterInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, WifiIndicatorMessage> {
        ControlledValue::Uncontrolled(
            DiscoveryFreshness::from(input.discovery)
                .value(&())
                .view(config, |()| {
                    PowerGlyph::Switch(SwitchPosition::from(input.radio_power)).view(config)
                }),
        )
    }

    fn update(
        &mut self,
        message: WifiIndicatorMessage,
        input: WifiAdapterInput<'_>,
        _state: &mut ChildState,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<WifiIndicatorMessage>> {
        let BusLink::Connected(system_bus) = input.system_bus else {
            return NodeAction::None;
        };
        match message {
            WifiIndicatorMessage::AllRadiosToggled => logged_failure_task(
                "toggle all Wi-Fi radios".to_owned(),
                toggle_wifi_radio(system_bus.clone()),
            )
            .into(),
            WifiIndicatorMessage::ConnectionToggled => NodeAction::None,
        }
    }
}
