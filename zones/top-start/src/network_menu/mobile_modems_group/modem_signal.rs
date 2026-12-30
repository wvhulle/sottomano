use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::{Gauge, percent_fill},
    node_tree::{ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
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

pub struct ModemSignal {
    pub state: ChildState,
    pub sections: BTreeMap<ModemSignalSection, SectionNode<ModemSignal>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModemSignalSection {
    Network,
    Hardware,
}

impl Default for ModemSignal {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    ModemSignalSection::Network,
                    SectionNode::<ModemSignal> {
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
                    SectionNode::<ModemSignal> {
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
        }
    }
}

impl Display for ModemSignal {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Signal")
    }
}

impl Index<ModemSignalSection> for ModemSignal {
    type Output = SectionNode<ModemSignal>;

    fn index(&self, section: ModemSignalSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ModemSignal {
    type ChildKey = ModemSignalSection;
    type Child = SectionNode<ModemSignal>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MobileModemInput<'parent>;
    type Message = ModemIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ModemSignalSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MobileModemGroup> for ModemSignal {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Broadcast(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: MobileModemInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ModemIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            signal_status_look(input.modem),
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
