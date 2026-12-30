use sottomano_compositor_model::{
    compositor_backend::CompositorFeatureSupport,
    compositor_styling_model::{CompositorStyling, ShellBlurDepth, StylingControl},
};
use sottomano_panel_nodes::group_indicators::{node_tree::Presence, slider_control::SliderControl};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_keys::window_styling_indicators::WindowStylingIndicatorKey,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;

use super::switch_heat_borders::SwitchHeatBorders;

pub struct WindowStylingControls {
    pub rules_file: CompositorRulesFile,
    pub blur_depth: ShellBlurDepth,
    pub corner_radius: SliderControl,
    pub gaps: SliderControl,
    pub switch_heat: SwitchHeatBorders,
    pub window_tagging: CompositorFeatureSupport,
}

pub(super) fn corner_radius_slider() -> SliderControl {
    SliderControl::new(
        WindowStylingIndicatorKey::CornerRadius.title(),
        0.0..=24.0,
        Phosphor::FrameCorners(Weight::Regular),
    )
    .icon_only()
    .readout(|value, _| format!("{} px", value.round()))
}

pub(super) fn gaps_slider() -> SliderControl {
    SliderControl::new(
        WindowStylingIndicatorKey::Gaps.title(),
        0.0..=48.0,
        Phosphor::Columns(Weight::Regular),
    )
    .icon_only()
    .readout(|value, _| format!("{} px", value.round()))
}

impl From<CompositorRulesFile> for WindowStylingControls {
    fn from(rules_file: CompositorRulesFile) -> Self {
        let defaults = CompositorStyling::default();
        let mut styling_controls = Self {
            rules_file,
            blur_depth: defaults.blur_depth,
            corner_radius: corner_radius_slider(),
            gaps: gaps_slider(),
            switch_heat: SwitchHeatBorders::default(),
            window_tagging: CompositorFeatureSupport::Missing,
        };
        styling_controls.adopt_styling(defaults);
        styling_controls
    }
}

impl WindowStylingControls {
    pub(super) fn control_support(&self, control: StylingControl) -> CompositorFeatureSupport {
        match (
            control,
            self.rules_file.facts.control_support.support(control),
        ) {
            (StylingControl::SwitchHeatBorders, CompositorFeatureSupport::Available) => {
                self.window_tagging
            }
            (_, styling_support) => styling_support,
        }
    }

    pub(super) fn control_presence(&self, control: StylingControl) -> Presence {
        match self.control_support(control) {
            CompositorFeatureSupport::Available => Presence::Listed,
            CompositorFeatureSupport::Missing => Presence::Unlisted,
        }
    }

    pub fn close_sliders(&mut self) {
        self.corner_radius.close();
        self.gaps.close();
    }
}
