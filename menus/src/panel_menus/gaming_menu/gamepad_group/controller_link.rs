use std::time::{Duration, SystemTime};

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionWidget, dictionary_table},
        input_report_sections::{KernelErrorListing, MeasuredReportTiming, ReportHealth},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    gamepad_controller_input::{
        accelerometer_report_timing::DeviceClock,
        evdev_gamepad_devices::{GamepadTransport, PhysicalGamepadLink},
    },
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelError,
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Frequency, frequency::megahertz, ratio::percent};

use super::{GamepadGroup, wifi_band_use::WifiBandUse};
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::gaming_menu::gamepad_group::{GamepadInteraction, GamepadMessage},
};

const LOWEST_FIVE_GIGAHERTZ_MEGAHERTZ: f64 = 4900.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WiredFallback {
    Connected,
    #[default]
    Absent,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BandSharing<'snapshot> {
    NoConflict,
    SharedWithWifi {
        network_name: &'snapshot str,
        frequency: Frequency,
        wired_fallback: WiredFallback,
    },
}

#[must_use]
pub fn wifi_band(frequency: Frequency) -> WifiBand {
    if frequency.get::<megahertz>() < LOWEST_FIVE_GIGAHERTZ_MEGAHERTZ {
        WifiBand::SharedWithBluetooth
    } else {
        WifiBand::ClearOfBluetooth
    }
}

fn two_point_four_gigahertz_channel(frequency: Frequency) -> u32 {
    ((frequency.get::<megahertz>() - 2407.0) / 5.0)
        .round()
        .max(0.0) as u32
}

fn gap_label(longest_gap: Duration) -> String {
    format!("{} ms", longest_gap.as_millis().max(1))
}

pub struct ControllerLink<'view> {
    pub transport: GamepadTransport,
    pub report_timing: MeasuredReportTiming,
    pub kernel_errors: Vec<&'view DeviceKernelError>,
    pub band_sharing: BandSharing<'view>,
}

impl ControllerLink<'_> {
    fn link_stability(&self) -> LinkStability {
        if self.report_timing.report_health() == ReportHealth::Degraded
            || !self.kernel_errors.is_empty()
        {
            LinkStability::Unstable
        } else {
            LinkStability::Stable
        }
    }

    fn interference_sections(&self) -> Vec<Section> {
        match self.band_sharing {
            BandSharing::SharedWithWifi {
                network_name,
                frequency,
                wired_fallback,
            } if matches!(self.transport, GamepadTransport::Bluetooth { .. }) => {
                let ethernet = match wired_fallback {
                    WiredFallback::Connected => Some(LabeledValue::new("Ethernet", "connected")),
                    WiredFallback::Absent => None,
                };
                let remedy = match wired_fallback {
                    WiredFallback::Connected => {
                        "Wi-Fi and Bluetooth share the 2.4 GHz band. Ethernet is connected, so \
                         turning Wi-Fi off frees the band for the controller."
                    }
                    WiredFallback::Absent => {
                        "Wi-Fi and Bluetooth share the 2.4 GHz band. Moving Wi-Fi to a 5 GHz \
                         network frees it for the controller."
                    }
                };
                vec![
                    Section::new(
                        "Interference",
                        dictionary_table(
                            [
                                LabeledValue::new("Wi-Fi network", network_name),
                                LabeledValue::new(
                                    "Frequency",
                                    Quantity::clock_megahertz(frequency),
                                ),
                                LabeledValue::new(
                                    "Channel",
                                    two_point_four_gigahertz_channel(frequency).to_string(),
                                ),
                            ]
                            .into_iter()
                            .chain(ethernet),
                        ),
                    ),
                    Section::new("Shared radio band", SectionWidget::paragraph(remedy)),
                ]
            }
            _ if matches!(self.transport, GamepadTransport::Bluetooth { .. })
                && self.link_stability() == LinkStability::Unstable =>
            {
                vec![Section::new(
                    "Unstable Bluetooth link",
                    SectionWidget::paragraph(
                        "Move the controller closer to the Bluetooth adapter, or connect it by \
                         cable.",
                    ),
                )]
            }
            _ => Vec::new(),
        }
    }
}

impl ControllerLink<'_> {
    pub fn hover_card(&self) -> Vec<Section> {
        [
            Some(
                self.report_timing
                    .report_section("Controller reports, last 2 s"),
            ),
            KernelErrorListing {
                kernel_errors: &self.kernel_errors,
            }
            .section(),
        ]
        .into_iter()
        .flatten()
        .chain(self.interference_sections())
        .collect::<Vec<_>>()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiBand {
    SharedWithBluetooth,
    ClearOfBluetooth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LinkStability {
    Unstable,
    Stable,
}

impl GamepadGroup {
    pub(super) fn controller_link<'view>(
        &'view self,
        slot: usize,
        link: &'view PhysicalGamepadLink,
        now: SystemTime,
    ) -> ControllerLink<'view> {
        ControllerLink {
            transport: link.transport,
            report_timing: self.report_timings.get(&slot).copied().map_or(
                MeasuredReportTiming::Pending,
                MeasuredReportTiming::Measured,
            ),
            kernel_errors: unexpired_events(&self.kernel_errors, now)
                .filter(|error| error.kernel_device == link.kernel_device)
                .collect(),
            band_sharing: match &self.wifi_band_use {
                WifiBandUse::ClearOfBluetooth => BandSharing::NoConflict,
                WifiBandUse::SharingBluetoothBand {
                    network_name,
                    frequency,
                } => BandSharing::SharedWithWifi {
                    network_name,
                    frequency: *frequency,
                    wired_fallback: self.wired_fallback,
                },
            },
        }
    }
}

impl<'model> PanelNode<'model> for ControllerLink<'model> {
    type Message = GamepadMessage;
    type Interaction = GamepadInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Controller lag")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            match self.link_stability() {
                LinkStability::Unstable => Phosphor::LinkBreak(Weight::Regular),
                LinkStability::Stable => Phosphor::Link(Weight::Regular),
            }
            .into(),
        )
    }

    fn status(&self) -> StatusLook {
        match self.link_stability() {
            LinkStability::Unstable => StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
            LinkStability::Stable => StatusLook::default(),
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for ControllerLink<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match self.report_timing {
                MeasuredReportTiming::Pending => ReadoutLabel::Unlabeled,
                MeasuredReportTiming::Measured(timing) => {
                    ReadoutLabel::Labeled(match timing.device_clock {
                        DeviceClock::Present(sent) => {
                            format!("{:.0}% lost", sent.lost_share.get::<percent>())
                        }
                        DeviceClock::Absent if timing.stalls > 0 => {
                            format!("{} stalls", timing.stalls)
                        }
                        DeviceClock::Absent => gap_label(timing.longest_gap),
                    })
                }
            },
            ..IndicatorReadout::default()
        }
    }
}
