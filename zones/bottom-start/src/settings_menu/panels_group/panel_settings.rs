use iced::Task;
use sottomano_panel_nodes::{
    group_indicators::slider_control::{ControlMessage, SliderControl},
    layer_appearance_controls::LayerAppearanceControls,
    panel_layout::GroupCollapsing,
};
use sottomano_shell_themes::{
    layer_appearance::ShellLayer,
    shell_appearance::{PanelContrast, PanelFraming, PanelGroupFraming},
    theme_overrides::PanelFramingOverrides,
};
use sottomano_surfaces::{
    background_runtime::sqlite_singleton_flag,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_keys::panels_indicators::PanelsIndicatorKey,
};

use super::PanelsMessage;

pub struct PanelFramingControls {
    pub theme_framing: PanelFraming,
    pub framing_overrides: PanelFramingOverrides,
    pub group_collapsing: GroupCollapsing,
    pub float_offset: SliderControl,
}

pub struct PanelSettings {
    pub framing_controls: PanelFramingControls,
    pub theme_contrast: PanelContrast,
    pub layer: LayerAppearanceControls,
}

impl Default for PanelSettings {
    fn default() -> Self {
        let mut framing_controls = PanelFramingControls {
            theme_framing: PanelFraming {
                group_framing: PanelGroupFraming::Joined,
                float_offset_px: 0.0,
            },
            framing_overrides: PanelFramingOverrides::default(),
            group_collapsing: GroupCollapsing::OnFocusLoss,
            float_offset: SliderControl::new(
                PanelsIndicatorKey::FloatOffset.title(),
                0.0..=24.0,
                Phosphor::ArrowsIn(Weight::Regular),
            )
            .icon_only()
            .readout(|value, _| format!("{} px", value.round())),
        };
        framing_controls.resample_float_offset();
        Self {
            framing_controls,
            theme_contrast: PanelContrast::Regular,
            layer: LayerAppearanceControls::from(ShellLayer::Panels),
        }
    }
}

impl PanelFramingControls {
    pub(super) fn resample_float_offset(&mut self) {
        self.float_offset.update(ControlMessage::SourceReported(
            self.framing_overrides
                .float_offset_px
                .resolved(self.theme_framing.float_offset_px),
        ));
    }
}

impl PanelSettings {
    pub fn load() -> Task<PanelsMessage> {
        Task::perform(
            sqlite_singleton_flag::load(GroupCollapsing::OnFocusLoss),
            PanelsMessage::CollapsingLoaded,
        )
    }

    #[must_use]
    pub fn float_offset_px(&self) -> f32 {
        self.framing_controls
            .float_offset
            .expanding_slider
            .synced_value
            .reported_value
    }

    #[must_use]
    pub fn group_framing(&self) -> PanelGroupFraming {
        let framing_controls = &self.framing_controls;
        framing_controls
            .framing_overrides
            .group_framing
            .resolved(framing_controls.theme_framing.group_framing)
    }

    #[must_use]
    pub fn framing(&self) -> PanelFraming {
        PanelFraming {
            group_framing: self.group_framing(),
            float_offset_px: self.float_offset_px(),
        }
    }

    pub fn close_sliders(&mut self) {
        self.framing_controls.float_offset.close();
        self.layer.close();
    }
}
