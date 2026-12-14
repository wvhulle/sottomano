use std::time::{Duration, SystemTime};

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table, shown_hover_card::HoverCard},
        input_report_sections::{KernelErrorListing, MeasuredReportTiming, ReportHealth},
        latest_source_value::{LatestSourceValue, combined_section},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    gamepad_controller_input::{
        accelerometer_report_timing::DeviceClock,
        evdev_gamepad_devices::{GamepadTransport, PhysicalGamepadLink},
    },
    network_connectivity::ethernet_connection::Ethernet,
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelError,
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Frequency, frequency::megahertz, ratio::percent};

use super::{
    ControllerRowFromParent, GamepadState, NetworkLinkReadings, wifi_band_use::WifiBandUse,
};

pub(super) const CONTROLLER_LINK_NAME: &str = "Controller lag";

const LOWEST_FIVE_GIGAHERTZ_MEGAHERTZ: f64 = 4900.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WiredFallback {
    Connected,
    #[default]
    Absent,
}

impl From<&LatestSourceValue<Ethernet>> for WiredFallback {
    fn from(ethernet: &LatestSourceValue<Ethernet>) -> Self {
        match ethernet.get() {
            Some(ethernet) if ethernet.connected_count() > 0 => WiredFallback::Connected,
            Some(_) | None => WiredFallback::Absent,
        }
    }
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
    pub gamepad_state: &'view GamepadState,
    pub network_links: NetworkLinkReadings<'view>,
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
                    combined_section(
                        "Interference",
                        self.network_links.wifi,
                        self.network_links.ethernet,
                        |_, _| {
                            SectionBody::from(dictionary_table(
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
                            ))
                        },
                    ),
                    Section::note("Shared radio band", remedy),
                ]
            }
            _ if matches!(self.transport, GamepadTransport::Bluetooth { .. })
                && self.link_stability() == LinkStability::Unstable =>
            {
                vec![Section::note(
                    "Unstable Bluetooth link",
                    "Move the controller closer to the Bluetooth adapter, or connect it by cable.",
                )]
            }
            _ => Vec::new(),
        }
    }
}

impl ControllerLink<'_> {
    fn glyph(&self) -> Phosphor {
        match self.link_stability() {
            LinkStability::Unstable => Phosphor::LinkBreak(Weight::Regular),
            LinkStability::Stable => Phosphor::Link(Weight::Regular),
        }
    }

    fn status_look(&self) -> StatusLook {
        match self.link_stability() {
            LinkStability::Unstable => StatusLook {
                activity: Activity::On,
                severity: Severity::Warning,
            },
            LinkStability::Stable => StatusLook::default(),
        }
    }

    fn label(&self) -> Option<String> {
        match self.report_timing {
            MeasuredReportTiming::Pending => None,
            MeasuredReportTiming::Measured(timing) => Some(match timing.device_clock {
                DeviceClock::Present(sent) => {
                    format!("{:.0}% lost", sent.lost_share.get::<percent>())
                }
                DeviceClock::Absent if timing.stalls > 0 => format!("{} stalls", timing.stalls),
                DeviceClock::Absent => gap_label(timing.longest_gap),
            }),
        }
    }

    pub fn sections(&self) -> Vec<Section> {
        [
            self.gamepad_state
                .roster
                .titled_section("Controller reports, last 2 s", |_| {
                    self.report_timing.report_body()
                }),
            self.network_links
                .kernel_errors
                .titled_section("Kernel messages", |_| {
                    KernelErrorListing {
                        kernel_errors: &self.kernel_errors,
                    }
                    .body()
                }),
        ]
        .into_iter()
        .chain(self.interference_sections())
        .collect()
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

impl GamepadState {
    pub(super) fn controller_link<'view>(
        &'view self,
        network_links: NetworkLinkReadings<'view>,
        slot: usize,
        link: &'view PhysicalGamepadLink,
        now: SystemTime,
    ) -> ControllerLink<'view> {
        ControllerLink {
            gamepad_state: self,
            network_links,
            transport: link.transport,
            report_timing: self
                .roster
                .get()
                .and_then(|roster| roster.report_timings.get(&slot).copied())
                .map_or(
                    MeasuredReportTiming::Pending,
                    MeasuredReportTiming::Measured,
                ),
            kernel_errors: unexpired_events(
                network_links
                    .kernel_errors
                    .get()
                    .map_or(&[][..], |kernel_errors| kernel_errors.errors.as_slice()),
                now,
            )
            .filter(|error| error.kernel_device == link.kernel_device)
            .collect(),
            band_sharing: match network_links.wifi.get().map(WifiBandUse::from) {
                Some(WifiBandUse::SharingBluetoothBand {
                    network_name,
                    frequency,
                }) => BandSharing::SharedWithWifi {
                    network_name,
                    frequency,
                    wired_fallback: WiredFallback::from(network_links.ethernet),
                },
                Some(WifiBandUse::ClearOfBluetooth) | None => BandSharing::NoConflict,
            },
        }
    }
}

pub struct ControllerLinkRow {
    pub state: IndicatorState,
}

impl PanelNode for ControllerLinkRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = ControllerRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        let Some(shown) = Some(from_parent.gamepad_state.controller_link(
            from_parent.network_links,
            from_parent.gamepad.slot,
            from_parent.link,
            clock.wall,
        )) else {
            return Space::new().into();
        };
        let glyph = shown.glyph();
        let look = shown.status_look();
        let label = shown.label();
        let icon_size_px = config.theme.font.icon_size_px;
        let value = move || -> Element<'node, NodeStateMessage> {
            match label.clone() {
                Some(label) => panel_text(&config.theme.font, label)
                    .style(look.text_style())
                    .into(),
                None => Space::new().into(),
            }
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => {
                let menu_row = MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |engagement| {
                            status_glyph(
                                IconGlyph::from(glyph),
                                look.engaged_as(engagement),
                                icon_size_px,
                            )
                        })
                        .value(value())
                        .toggles(self.state.toggles(config, parent_state)),
                );
                menu_row.view(layout, menu_metrics(config))
            }
            DrawPlacement::PanelItem => {
                PanelItem::new(status_glyph(IconGlyph::from(glyph), look, icon_size_px))
                    .value(value())
                    .view(&self.state, parent_state, config)
            }
            DrawPlacement::Handle(_) => value(),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for ControllerLinkRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(CONTROLLER_LINK_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            from_parent
                .gamepad_state
                .controller_link(
                    from_parent.network_links,
                    from_parent.gamepad.slot,
                    from_parent.link,
                    clock.wall,
                )
                .sections()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
