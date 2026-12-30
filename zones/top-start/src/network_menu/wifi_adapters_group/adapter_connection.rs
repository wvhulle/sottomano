use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures,
        PowerGlyph, Presence, PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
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

pub struct AdapterConnection {
    pub state: ChildState,
    pub sections: BTreeMap<AdapterConnectionSection, SectionNode<AdapterConnection>>,
    pub press_states: PressStates<AdapterConnection, SwitchPosition>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdapterConnectionSection {
    Adapter,
    RadioStatistics,
}

impl Default for AdapterConnection {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    AdapterConnectionSection::Adapter,
                    SectionNode::<AdapterConnection>::listed(
                        "Adapter",
                        |_node, input, _config, _clock| {
                            input.discovery.section(|_| {
                                SectionBody::from(dictionary_table([
                                    LabeledValue::new(
                                        "Interface Name",
                                        input.adapter.device.as_str(),
                                    ),
                                    LabeledValue::new(
                                        "Connection",
                                        input.adapter.link_state.label(),
                                    ),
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
}

impl Display for AdapterConnection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Connection")
    }
}

impl Index<AdapterConnectionSection> for AdapterConnection {
    type Output = SectionNode<AdapterConnection>;

    fn index(&self, section: AdapterConnectionSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AdapterConnection {
    type ChildKey = AdapterConnectionSection;
    type Child = SectionNode<AdapterConnection>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WifiAdapterInput<'parent>;
    type Message = WifiIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = AdapterConnectionSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WifiAdapterGroup> for AdapterConnection {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: WifiAdapterInput<'_>, _clock: Clock) -> Presence {
        match input.radio_power {
            RadioPower::On => Presence::Listed,
            RadioPower::Off => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ToggleRight(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: WifiAdapterInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, WifiIndicatorMessage> {
        let link_state = input.adapter.link_state;
        let glyph = match link_state {
            LinkPhase::Up => self.node_glyph(),
            LinkPhase::Switching | LinkPhase::Down => Phosphor::ToggleLeft(Weight::Regular).into(),
        };
        status_glyph(
            glyph,
            StatusLook::from(link_state),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: WifiAdapterInput<'node>,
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

    fn gestures<'node>(
        &'node self,
        input: WifiAdapterInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, WifiIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
