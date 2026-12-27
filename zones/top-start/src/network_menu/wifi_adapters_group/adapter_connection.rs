use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, ChildEvent, ChildState, GestureResponse, IndexedIndicator, IndicatorNode,
        IndicatorState, NodeAction, PowerGlyph, Presence, PressStates, SectionNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_wifi_adapter;
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        network_manager_proxies::{LinkPhase, RadioPower},
        wifi_connection::{AdapterAddressing, WifiAdapterDetails, WifiDetailsSource},
    },
};
use sottomano_toml_config::Config;

use super::wifi_adapter::{WifiAdapterGroup, WifiAdapterInput, WifiIndicatorMessage};
use crate::network_menu::{
    discovery_freshness::DiscoveryFreshness, interface_address_sections::link_stats_rows,
};

fn adapter_radio_stats_section(details: &WifiAdapterDetails) -> SectionBody {
    let AdapterAddressing::Addressed(addressing) = &details.addressing else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the adapter is disconnected".into()),
        };
    };
    SectionBody::from(dictionary_table(link_stats_rows(
        "Radio Speed",
        addressing.bitrate,
        addressing.mtu,
        addressing.fault_counters,
    )))
}

pub struct AdapterConnection;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdapterConnectionSection {
    Adapter,
    RadioStatistics,
}

pub fn adapter_connection_indicator()
-> IndexedIndicator<AdapterConnection, AdapterConnectionSection, SwitchPosition> {
    IndexedIndicator {
        node: AdapterConnection,
        sections: BTreeMap::from([
            (
                AdapterConnectionSection::Adapter,
                SectionNode::<AdapterConnection>::listed(
                    "Adapter",
                    |_node, input, _config, _clock| {
                        input.discovery.section(|_| {
                            SectionBody::from(dictionary_table([
                                LabeledValue::new("Interface Name", input.adapter.device.as_str()),
                                LabeledValue::new("Connection", input.adapter.link_state.label()),
                            ]))
                        })
                    },
                ),
            ),
            (
                AdapterConnectionSection::RadioStatistics,
                SectionNode::<AdapterConnection>::listed(
                    WifiDetailsSource::NAME,
                    |_node, input, _config, _clock| {
                        input.adapter_detail_section(adapter_radio_stats_section)
                    },
                ),
            ),
        ]),
        press_states: PressStates::<AdapterConnection, SwitchPosition>::switched(
            |_node, input| PressOffer::Offered(SwitchPosition::from(input.adapter.link_state)),
            SwitchPressTexts {
                turns_on: "connect this Wi-Fi adapter",
                turns_off: "disconnect this Wi-Fi adapter",
            },
            |_node, position, _input, _config| GestureResponse::Switches {
                position,
                message: WifiIndicatorMessage::ConnectionToggled,
            },
        ),
    }
}

impl Display for AdapterConnection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Connection")
    }
}

impl IndicatorNode for AdapterConnection {
    type Group = WifiAdapterGroup;

    fn presence(&self, input: WifiAdapterInput<'_>) -> Presence {
        match input.radio_power {
            RadioPower::On => Presence::Listed,
            RadioPower::Off => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        input: WifiAdapterInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, WifiIndicatorMessage> {
        let link_state = input.adapter.link_state;
        let glyph = match link_state {
            LinkPhase::Up => Phosphor::ToggleRight(Weight::Regular),
            LinkPhase::Switching | LinkPhase::Down => Phosphor::ToggleLeft(Weight::Regular),
        };
        status_glyph(
            glyph.into(),
            StatusLook::from(link_state),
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
                    PowerGlyph::Switch(SwitchPosition::from(input.adapter.link_state)).view(config)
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
            WifiIndicatorMessage::ConnectionToggled => logged_failure_task(
                format!("toggle Wi-Fi adapter {}", input.adapter.device),
                toggle_wifi_adapter(system_bus.clone(), input.adapter.device.clone()),
            )
            .into(),
            WifiIndicatorMessage::AllRadiosToggled => NodeAction::None,
        }
    }
}
