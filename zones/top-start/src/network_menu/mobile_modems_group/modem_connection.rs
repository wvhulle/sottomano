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
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_mobile_modem;
use sottomano_system_readings::network_connectivity::{
    modem_manager_mobile::{Mobile, ModemFailure, ModemState},
    network_manager_proxies::{LinkPhase, RadioPower},
};
use sottomano_toml_config::Config;

use super::mobile_modem::{MobileModemGroup, MobileModemInput, ModemIndicatorMessage};
use crate::network_menu::discovery_freshness::DiscoveryFreshness;

fn connection_section(modem: &Mobile) -> SectionBody {
    let failure_reason = match modem.state {
        ModemState::Failed { reason } if reason != ModemFailure::Unspecified => {
            vec![LabeledValue::new("Failure Reason", reason.label())]
        }
        _ => Vec::new(),
    };
    SectionBody::from(dictionary_table(
        [LabeledValue::new("Connection State", modem.state.label())]
            .into_iter()
            .chain(failure_reason),
    ))
}

pub struct ModemConnection {
    pub state: ChildState,
    pub sections: BTreeMap<ModemConnectionSection, SectionNode<ModemConnection>>,
    pub press_states: PressStates<ModemConnection, SwitchPosition>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModemConnectionSection {
    Status,
}

impl Default for ModemConnection {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                ModemConnectionSection::Status,
                SectionNode::<ModemConnection> {
                    title: "Status",
                    presence: |_node, input| match input.modem.state {
                        ModemState::Unreported => Presence::Unlisted,
                        _ => Presence::Listed,
                    },
                    draw: |_node, input, _config, _clock| {
                        input.discovery.section(|_| connection_section(input.modem))
                    },
                },
            )]),
            press_states: PressStates::<ModemConnection, SwitchPosition>::switched(
                |_node, input| PressOffer::Offered(SwitchPosition::from(input.modem.link_state())),
                SwitchPressTexts {
                    turns_on: "connect this modem",
                    turns_off: "disconnect this modem",
                },
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: ModemIndicatorMessage::ConnectionToggled,
                },
            ),
        }
    }
}

impl Display for ModemConnection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Connection")
    }
}

impl Index<ModemConnectionSection> for ModemConnection {
    type Output = SectionNode<ModemConnection>;

    fn index(&self, section: ModemConnectionSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ModemConnection {
    type ChildKey = ModemConnectionSection;
    type Child = SectionNode<ModemConnection>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MobileModemInput<'parent>;
    type Message = ModemIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ModemConnectionSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MobileModemGroup> for ModemConnection {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: MobileModemInput<'_>, _clock: Clock) -> Presence {
        match input.modem.radio_power() {
            RadioPower::On => Presence::Listed,
            RadioPower::Off => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ToggleRight(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: MobileModemInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ModemIndicatorMessage> {
        let link_state = input.modem.link_state();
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
        input: MobileModemInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ModemIndicatorMessage> {
        ControlledValue::Uncontrolled(
            DiscoveryFreshness::from(input.discovery)
                .value(&())
                .view(config, |()| {
                    PowerGlyph::Switch(SwitchPosition::from(input.modem.link_state())).view(config)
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
            ModemIndicatorMessage::ConnectionToggled => logged_failure_task(
                format!("toggle modem {}", input.modem.modem_path),
                toggle_mobile_modem(system_bus.clone(), input.modem.modem_path.clone()),
            )
            .into(),
            ModemIndicatorMessage::AllRadiosToggled => NodeAction::None,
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
