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

pub struct ModemConnection;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModemConnectionSection {
    Status,
}

pub fn modem_connection_indicator()
-> IndexedIndicator<ModemConnection, ModemConnectionSection, SwitchPosition> {
    IndexedIndicator {
        node: ModemConnection,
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

impl Display for ModemConnection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Connection")
    }
}

impl IndicatorNode for ModemConnection {
    type Group = MobileModemGroup;

    fn presence(&self, input: MobileModemInput<'_>) -> Presence {
        match input.modem.radio_power() {
            RadioPower::On => Presence::Listed,
            RadioPower::Off => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        input: MobileModemInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ModemIndicatorMessage> {
        let link_state = input.modem.link_state();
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
        input: MobileModemInput<'node>,
        _state: &IndicatorState,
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
        _state: &mut ChildState,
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
}
