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
        PowerGlyph, PressStates, SectionNode,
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
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_mobile_radio;
use sottomano_system_readings::network_connectivity::network_manager_proxies::RadioPower;
use sottomano_toml_config::Config;

use super::mobile_modem::{MobileModemGroup, MobileModemInput, ModemIndicatorMessage};
use crate::network_menu::discovery_freshness::DiscoveryFreshness;

pub struct AllMobileRadios {
    pub state: ChildState,
    pub sections: BTreeMap<AllMobileRadiosSection, SectionNode<AllMobileRadios>>,
    pub press_states: PressStates<AllMobileRadios, SwitchPosition>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AllMobileRadiosSection {
    RadioPower,
}

impl Default for AllMobileRadios {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                AllMobileRadiosSection::RadioPower,
                SectionNode::<AllMobileRadios>::listed(
                    "Status",
                    |_node, input, _config, _clock| {
                        input.discovery.section(|_| {
                            SectionBody::from(dictionary_table([LabeledValue::new(
                                "All mobile radios",
                                input.any_radio_power.label(),
                            )]))
                        })
                    },
                ),
            )]),
            press_states: PressStates::<AllMobileRadios, SwitchPosition>::switched(
                |_node, input| PressOffer::Offered(SwitchPosition::from(input.any_radio_power)),
                SwitchPressTexts {
                    turns_on: "turn all mobile radios on",
                    turns_off: "turn all mobile radios off",
                },
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: ModemIndicatorMessage::AllRadiosToggled,
                },
            ),
        }
    }
}

impl Display for AllMobileRadios {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("All mobile radios")
    }
}

impl Index<AllMobileRadiosSection> for AllMobileRadios {
    type Output = SectionNode<AllMobileRadios>;

    fn index(&self, section: AllMobileRadiosSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AllMobileRadios {
    type ChildKey = AllMobileRadiosSection;
    type Child = SectionNode<AllMobileRadios>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MobileModemInput<'parent>;
    type Message = ModemIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = AllMobileRadiosSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MobileModemGroup> for AllMobileRadios {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::CellSignalFull(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: MobileModemInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ModemIndicatorMessage> {
        let glyph = match input.any_radio_power {
            RadioPower::On => self.node_glyph(),
            RadioPower::Off => Phosphor::CellSignalSlash(Weight::Regular).into(),
        };
        status_glyph(
            glyph,
            StatusLook::from(SwitchPosition::from(input.any_radio_power)),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: MobileModemInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ModemIndicatorMessage> {
        ControlledValue::Uncontrolled(
            DiscoveryFreshness::from(input.discovery)
                .value(&())
                .view(config, |()| {
                    PowerGlyph::Switch(SwitchPosition::from(input.any_radio_power)).view(config)
                }),
        )
    }

    fn update(
        &mut self,
        message: ModemIndicatorMessage,
        input: MobileModemInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<ModemIndicatorMessage>> {
        let BusLink::Connected(system_bus) = input.system_bus else {
            return NodeAction::None;
        };
        match message {
            ModemIndicatorMessage::AllRadiosToggled => logged_failure_task(
                "toggle all mobile radios".to_owned(),
                toggle_mobile_radio(system_bus.clone()),
            )
            .into(),
            ModemIndicatorMessage::ConnectionToggled => NodeAction::None,
        }
    }

    fn gestures<'node>(
        &'node self,
        input: MobileModemInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, ModemIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
