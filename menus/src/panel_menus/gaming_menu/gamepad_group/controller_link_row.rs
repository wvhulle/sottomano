use std::time::{Duration, SystemTime};

use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionWidget, dictionary_table, hover_card_source_delivery::HoverCard,
        },
        input_report_sections::{KernelErrorListing, MeasuredReportTiming, ReportHealth},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    gamepad_controller_input::{
        accelerometer_report_timing::DeviceClock,
        evdev_gamepad_devices::{GamepadTransport, InputRoute, PhysicalGamepadLink},
    },
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelError,
};
use sottomano_toml_config::severity::Severity;
use uom::si::{f64::Frequency, frequency::megahertz, ratio::percent};

use super::{GamepadGroup, wifi_band_use::WifiBandUse};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        gaming_menu::gamepad_group::ControllerGroupNode, menu_routing::PanelMenusMessage,
    },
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

pub struct ControllerLinkIndicator<'view> {
    pub transport: GamepadTransport,
    pub report_timing: MeasuredReportTiming,
    pub kernel_errors: Vec<&'view DeviceKernelError>,
    pub band_sharing: BandSharing<'view>,
}

impl ControllerLinkIndicator<'_> {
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

impl<'view> ControllerLinkIndicator<'view> {
    pub fn indicator(self) -> GroupIndicator<'view> {
        let (glyph, state) = if self.link_stability() == LinkStability::Unstable {
            (
                Phosphor::LinkBreak(Weight::Regular),
                StatusLook {
                    severity: Severity::Warning,
                    ..StatusLook::default()
                },
            )
        } else {
            (Phosphor::Link(Weight::Regular), StatusLook::default())
        };
        let label = match self.report_timing {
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
        };
        GroupIndicator::glyph_only("Controller lag", glyph.into())
            .with_status_look(state)
            .with_readout(IndicatorReadout {
                label,
                gauge: ReadoutGauge::Ungauged,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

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
    pub(super) fn controller_link_rows<'view>(
        &'view self,
        slot: usize,
        link: &'view PhysicalGamepadLink,
        now: SystemTime,
    ) -> Vec<GroupIndicator<'view>> {
        if matches!(link.transport, GamepadTransport::Bluetooth { .. })
            || link.input_route != InputRoute::Kernel
        {
            return Vec::new();
        }
        vec![self.link_indicator(slot, link, now).indicator()]
    }

    fn link_indicator<'view>(
        &'view self,
        slot: usize,
        link: &'view PhysicalGamepadLink,
        now: SystemTime,
    ) -> ControllerLinkIndicator<'view> {
        ControllerLinkIndicator {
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

pub struct ControllerLinkRow<'model> {
    pub group: ControllerGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for ControllerLinkRow<'model> {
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
