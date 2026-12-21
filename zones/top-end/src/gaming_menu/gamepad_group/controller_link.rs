use corredo::popovers::{MenuRow, MenuRowContent};
use gamepad_steer_proxy::{
    connected_controllers::PhysicalController,
    connected_gamepads::PhysicalGamepadLink,
    link_health::{BandSharing, DeviceKernelError, LinkStability, MeasuredReportTiming},
    radio_band_sharing::{WiredFallback, two_point_four_gigahertz_channel},
};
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
        input_report_sections::{
            KernelErrorListing, KernelErrorSpan, ListedKernelError, ReportTimingListing,
        },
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
use sottomano_toml_config::{Config, severity::Severity};

use super::{ControllerRowFromParent, GamepadState};

pub(super) const CONTROLLER_LINK_NAME: &str = "Controller lag";

pub struct ControllerLink<'view> {
    pub gamepad_state: &'view GamepadState,
    pub report_timing: MeasuredReportTiming,
    pub kernel_errors: &'view [DeviceKernelError],
    pub stability: LinkStability,
    pub band_sharing: BandSharing<'view>,
}

impl ControllerLink<'_> {
    fn glyph(&self) -> Phosphor {
        match self.stability {
            LinkStability::Unstable => Phosphor::LinkBreak(Weight::Regular),
            LinkStability::Stable => Phosphor::Link(Weight::Regular),
        }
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

    fn interference_section(&self) -> Option<Section> {
        let BandSharing::SharedWithWifi {
            network_name,
            frequency,
            wired_fallback,
        } = self.band_sharing
        else {
            return None;
        };
        let ethernet = match wired_fallback {
            WiredFallback::Connected => Some(LabeledValue::new("Ethernet", "connected")),
            WiredFallback::Absent => None,
        };
        Some(
            self.gamepad_state
                .radio_surroundings
                .titled_section("Interference", |_| {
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
                }),
        )
    }

    pub fn sections(&self, physical: PhysicalController<'_>) -> Vec<Section> {
        [
            self.gamepad_state
                .controllers
                .titled_section("Controller reports, last 2 s", |_| {
                    ReportTimingListing {
                        report_timing: self.report_timing,
                    }
                    .body()
                }),
            self.gamepad_state
                .controllers
                .titled_section("Kernel messages", |_| {
                    KernelErrorListing {
                        span: KernelErrorSpan::SinceConnected,
                        kernel_errors: self
                            .kernel_errors
                            .iter()
                            .map(ListedKernelError::from)
                            .collect(),
                    }
                    .body()
                }),
        ]
        .into_iter()
        .chain(self.interference_section())
        .chain(self.link_note(physical))
        .collect()
    }

    fn link_note(&self, physical: PhysicalController<'_>) -> Option<Section> {
        let radio_surroundings = self.gamepad_state.radio_surroundings.get()?;
        let controllers = self.gamepad_state.controllers.get()?;
        radio_surroundings
            .link_note(controllers, physical)
            .map(Section::from)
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
            gamepad_state: self,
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
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        let shown = from_parent
            .gamepad_state
            .controller_link(from_parent.gamepad.slot, from_parent.link);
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
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = from_parent
            .gamepad_state
            .controller_link(from_parent.gamepad.slot, from_parent.link)
            .sections(PhysicalController {
                gamepad: from_parent.gamepad,
                link: from_parent.link,
            });
        self.gestures(config, from_parent).hover_card(sections)
    }
}
