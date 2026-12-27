use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::{Gauge, percent_fill},
    node_tree::{
        IndexedIndicator, IndicatorNode, IndicatorState, Presence, PressStates, SectionNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hardware_identity_sections::HardwareIdentity,
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::network_connectivity::{
    modem_manager_mobile::{
        Mobile, MobileOperator, NetworkRegistration, SignalFreshness, SignalQuality,
    },
    network_manager_proxies::LinkPhase,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::mobile_modem::{MobileModemGroup, MobileModemInput, ModemIndicatorMessage};
use crate::network_menu::{
    discovery_freshness::DiscoveryFreshness, interface_address_sections::signal_level,
};

fn signal_status_look(modem: &Mobile) -> StatusLook {
    let signal_severity = match modem.signal {
        SignalQuality::Measured { percent, .. } => signal_level(percent),
        SignalQuality::Unmeasured => Severity::Normal,
    };
    match modem.link_state() {
        LinkPhase::Switching => StatusLook {
            activity: Activity::Pending,
            ..StatusLook::default()
        },
        LinkPhase::Up => StatusLook {
            severity: signal_severity,
            ..StatusLook::default()
        },
        LinkPhase::Down => StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        },
    }
}

fn network_entries(modem: &Mobile) -> Vec<LabeledValue> {
    let carrier = match &modem.operator {
        MobileOperator::Named(operator) => {
            vec![LabeledValue::new("Carrier", operator.as_str())]
        }
        MobileOperator::Unannounced => Vec::new(),
    };
    let technology = (!modem.technology.is_empty())
        .then(|| LabeledValue::new("Network Type", modem.technology.join(", ")));
    let signal_strength = match modem.signal {
        SignalQuality::Measured { percent, freshness } => {
            let signal_suffix = match freshness {
                SignalFreshness::Recent => "",
                SignalFreshness::Cached => " (cached)",
            };
            vec![LabeledValue::new(
                "Signal Strength",
                format!("{percent}%{signal_suffix}"),
            )]
        }
        SignalQuality::Unmeasured => Vec::new(),
    };
    let registration = (modem.registration != NetworkRegistration::Unreported)
        .then(|| LabeledValue::new("Network Registration", modem.registration.label()));
    carrier
        .into_iter()
        .chain(technology)
        .chain(signal_strength)
        .chain(registration)
        .collect()
}

pub struct ModemSignal;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModemSignalSection {
    Network,
    Hardware,
}

pub fn modem_signal_indicator()
-> IndexedIndicator<ModemSignal, ModemSignalSection, (), MobileModemGroup> {
    IndexedIndicator {
        node: ModemSignal,
        sections: BTreeMap::from([
            (
                ModemSignalSection::Network,
                SectionNode::<ModemSignal, MobileModemGroup> {
                    title: "Network",
                    presence: |_node, input| {
                        if network_entries(input.modem).is_empty() {
                            Presence::Unlisted
                        } else {
                            Presence::Listed
                        }
                    },
                    draw: |_node, input, _config, _clock| {
                        input.discovery.section(|_| {
                            SectionBody::from(dictionary_table(network_entries(input.modem)))
                        })
                    },
                },
            ),
            (
                ModemSignalSection::Hardware,
                SectionNode::<ModemSignal, MobileModemGroup> {
                    title: "Hardware",
                    presence: |_node, input| {
                        if HardwareIdentity::from(input.modem).identity_rows.is_empty() {
                            Presence::Unlisted
                        } else {
                            Presence::Listed
                        }
                    },
                    draw: |_node, input, _config, _clock| {
                        input.discovery.section(|_| {
                            SectionBody::from(dictionary_table(
                                HardwareIdentity::from(input.modem).identity_rows,
                            ))
                        })
                    },
                },
            ),
        ]),
        press_states: PressStates::default(),
    }
}

impl Display for ModemSignal {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Signal")
    }
}

impl IndicatorNode<MobileModemGroup> for ModemSignal {
    fn icon<'node>(
        &'node self,
        input: MobileModemInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ModemIndicatorMessage> {
        status_glyph(
            Phosphor::Broadcast(Weight::Regular).into(),
            signal_status_look(input.modem),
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
                .value(input.modem)
                .view(config, |modem| match modem.signal {
                    SignalQuality::Measured { percent, .. } => Gauge::new(
                        percent_fill(percent),
                        signal_status_look(modem),
                        config.theme.font.icon_size_px,
                        config.theme.line_widths.fill_gauges,
                    )
                    .into(),
                    SignalQuality::Unmeasured => Space::new().into(),
                }),
        )
    }
}
