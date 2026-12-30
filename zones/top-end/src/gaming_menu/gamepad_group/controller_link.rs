use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use gamepad_steer_proxy::{
    connected_controllers::PhysicalController,
    connected_gamepads::{GamepadTransport, InputRoute, PhysicalGamepadLink},
    controller_notes::ControllerNote,
    link_health::{BandSharing, DeviceKernelError, LinkStability, MeasuredReportTiming},
    radio_band_sharing::{WiredFallback, two_point_four_gigahertz_channel},
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table},
        input_report_sections::{
            KernelErrorListing, KernelErrorSpan, ListedKernelError, ReportTimingListing,
        },
        value_cells::LabeledValue,
    },
    indicator_keys::controller_indicators::ControllerIndicatorKey,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{ControllerGroup, ControllerIndicatorMessage, ControllerInput, GamepadState};

pub struct ControllerLink<'view> {
    pub report_timing: MeasuredReportTiming,
    pub kernel_errors: &'view [DeviceKernelError],
    pub stability: LinkStability,
    pub band_sharing: BandSharing<'view>,
}

const fn stability_glyph(stability: LinkStability) -> Phosphor {
    match stability {
        LinkStability::Unstable => Phosphor::LinkBreak(Weight::Regular),
        LinkStability::Stable => Phosphor::Link(Weight::Regular),
    }
}

impl ControllerLink<'_> {
    fn glyph(&self) -> Phosphor {
        stability_glyph(self.stability)
    }

    fn status_look(&self) -> StatusLook {
        match self.stability {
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
            MeasuredReportTiming::Measured(timing) => Some(timing.to_string()),
        }
    }
}

impl GamepadState {
    pub(super) fn controller_link<'view>(
        &'view self,
        slot: usize,
        link: &'view PhysicalGamepadLink,
    ) -> ControllerLink<'view> {
        let controllers = self.controllers.get();
        ControllerLink {
            report_timing: controllers.map_or(MeasuredReportTiming::Pending, |controllers| {
                controllers.report_timing(slot)
            }),
            kernel_errors: controllers
                .map_or(&[][..], |controllers| controllers.link_kernel_errors(slot)),
            stability: controllers.map_or(LinkStability::Stable, |controllers| {
                controllers.link_stability(slot)
            }),
            band_sharing: self
                .radio_surroundings
                .get()
                .map_or(BandSharing::NoConflict, |radio_surroundings| {
                    radio_surroundings.band_sharing(link)
                }),
        }
    }
}

fn band_sharing_presence(band_sharing: &BandSharing<'_>) -> Presence {
    match band_sharing {
        BandSharing::SharedWithWifi { .. } => Presence::Listed,
        BandSharing::NoConflict => Presence::Unlisted,
    }
}

impl<'parent> ControllerInput<'parent> {
    fn controller_link(self) -> ControllerLink<'parent> {
        self.gamepad_state
            .controller_link(self.gamepad.slot, self.link)
    }

    fn unstable_link_note(self) -> Option<ControllerNote> {
        match self.controller_link().band_sharing {
            BandSharing::SharedWithWifi { .. } => None,
            BandSharing::NoConflict => self.gamepad_state.radio_surroundings.get()?.link_note(
                self.gamepad_state.controllers.get()?,
                PhysicalController {
                    gamepad: self.gamepad,
                    link: self.link,
                },
            ),
        }
    }

    fn interference_body(self) -> SectionBody {
        let BandSharing::SharedWithWifi {
            network_name,
            frequency,
            wired_fallback,
        } = self.controller_link().band_sharing
        else {
            return SectionBody::from(dictionary_table([]));
        };
        let ethernet = match wired_fallback {
            WiredFallback::Connected => Some(LabeledValue::new("Ethernet", "connected")),
            WiredFallback::Absent => None,
        };
        SectionBody::from(dictionary_table(
            [
                LabeledValue::new("Wi-Fi network", network_name.to_string()),
                LabeledValue::new("Frequency", Quantity::clock_megahertz(frequency)),
                LabeledValue::new(
                    "Channel",
                    two_point_four_gigahertz_channel(frequency).to_string(),
                ),
            ]
            .into_iter()
            .chain(ethernet),
        ))
    }
}

pub struct ControllerLag {
    pub state: ChildState,
    pub sections: BTreeMap<ControllerLagSection, SectionNode<ControllerLag>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControllerLagSection {
    Reports,
    KernelMessages,
    Interference,
    SharedBand,
    UnstableLink,
}

impl Default for ControllerLag {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    ControllerLagSection::Reports,
                    SectionNode::<ControllerLag>::listed(
                        "Controller reports, last 2 s",
                        |_node, input, _config, _clock| {
                            input.gamepad_state.controllers.titled_section(
                                "Controller reports, last 2 s",
                                |_| {
                                    ReportTimingListing {
                                        report_timing: input.controller_link().report_timing,
                                    }
                                    .body()
                                },
                            )
                        },
                    ),
                ),
                (
                    ControllerLagSection::KernelMessages,
                    SectionNode::<ControllerLag>::listed(
                        "Kernel messages",
                        |_node, input, _config, _clock| {
                            input.gamepad_state.controllers.titled_section(
                                "Kernel messages",
                                |_| {
                                    KernelErrorListing {
                                        span: KernelErrorSpan::SinceConnected,
                                        kernel_errors: input
                                            .controller_link()
                                            .kernel_errors
                                            .iter()
                                            .map(ListedKernelError::from)
                                            .collect(),
                                    }
                                    .body()
                                },
                            )
                        },
                    ),
                ),
                (
                    ControllerLagSection::Interference,
                    SectionNode {
                        title: "Interference",
                        presence: |_node: &ControllerLag, input| {
                            band_sharing_presence(&input.controller_link().band_sharing)
                        },
                        draw: |_node, input, _config, _clock| {
                            input
                                .gamepad_state
                                .radio_surroundings
                                .titled_section("Interference", |_| input.interference_body())
                        },
                    },
                ),
                (
                    ControllerLagSection::SharedBand,
                    SectionNode {
                        title: "Shared radio band",
                        presence: |_node: &ControllerLag, input| {
                            band_sharing_presence(&input.controller_link().band_sharing)
                        },
                        draw: |_node, input, _config, _clock| match input
                            .controller_link()
                            .band_sharing
                            .note()
                        {
                            Some(note) => Section::from(note),
                            None => Section::note(
                                "Shared radio band",
                                "no Wi-Fi network shares the controller's band",
                            ),
                        },
                    },
                ),
                (
                    ControllerLagSection::UnstableLink,
                    SectionNode {
                        title: "Unstable Bluetooth link",
                        presence: |_node: &ControllerLag, input| match input.unstable_link_note() {
                            Some(_) => Presence::Listed,
                            None => Presence::Unlisted,
                        },
                        draw: |_node, input, _config, _clock| match input.unstable_link_note() {
                            Some(note) => Section::from(note),
                            None => Section::note("Unstable Bluetooth link", "the link is stable"),
                        },
                    },
                ),
            ]),
        }
    }
}

impl Display for ControllerLag {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ControllerIndicatorKey::Link.fmt(formatter)
    }
}

impl Index<ControllerLagSection> for ControllerLag {
    type Output = SectionNode<ControllerLag>;

    fn index(&self, section: ControllerLagSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ControllerLag {
    type ChildKey = ControllerLagSection;
    type Child = SectionNode<ControllerLag>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ControllerInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = ControllerLagSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ControllerGroup> for ControllerLag {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: ControllerInput<'_>, _clock: Clock) -> Presence {
        if !matches!(input.link.transport, GamepadTransport::Bluetooth { .. })
            && input.link.input_route == InputRoute::Kernel
        {
            Presence::Listed
        } else {
            Presence::Unlisted
        }
    }
    fn node_glyph(&self) -> IconGlyph {
        stability_glyph(LinkStability::Stable).into()
    }

    fn icon<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ControllerIndicatorMessage> {
        let shown = input.controller_link();
        status_glyph(
            shown.glyph().into(),
            shown.status_look(),
            config.theme.font.icon_size_px,
        )
    }
    fn value<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ControllerIndicatorMessage> {
        let shown = input.controller_link();
        match shown.label() {
            Some(label) => ControlledValue::Uncontrolled(
                panel_text(&config.theme.font, label)
                    .style(shown.status_look().text_style())
                    .into(),
            ),
            None => ControlledValue::Absent,
        }
    }
}
