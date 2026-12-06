use sottomano_compositor_model::{
    compositor_backend::CompositorFeatureSupport,
    compositor_styling_model::{ShellBlurDepth, StylingControl},
};
use sottomano_compositors::compositor_connection::CompositorKind;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{CompositorStylingGroup, CompositorStylingMessage};
use crate::group_indicators::{
    glyph_headline::GlyphHeadline,
    indicator_drawing::NodeIcon,
    panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
    slider_control::{SliderControl, slider_control_indicator::SliderIndicator},
    toggle_control::{IconToggle, SwitchPosition, SwitchPresses, ToggleIndicator},
};

impl From<ShellBlurDepth> for SwitchPosition {
    fn from(blur_depth: ShellBlurDepth) -> Self {
        match blur_depth {
            ShellBlurDepth::WallpaperOnly => SwitchPosition::On,
            ShellBlurDepth::WindowsBehind => SwitchPosition::Off,
        }
    }
}

fn xray_toggle(blur_depth: ShellBlurDepth) -> IconToggle {
    IconToggle::new(
        "X-ray",
        Phosphor::Eye(Weight::Regular),
        blur_depth,
        SwitchPresses {
            turning_on: "blur only the wallpaper, hiding windows behind the shell",
            turning_off: "blur the windows behind the shell too",
        },
    )
}

fn compositor_face(compositor: Option<CompositorKind>) -> IconGlyph {
    match compositor.map(CompositorKind::name) {
        Some("niri") => SimpleIcon::niri.into(),
        Some("sway") => SimpleIcon::Sway.into(),
        Some("Hyprland") => SimpleIcon::Hyprland.into(),
        _ => Phosphor::AppWindow(Weight::Regular).into(),
    }
}

impl CompositorStylingGroup {
    fn styling_card(&self, fallback: Vec<Section>) -> Vec<Section> {
        let Some(unwritable) = self.rules_file.unwritable() else {
            return fallback;
        };
        vec![Section::new(
            "The compositor rules are not written",
            dictionary_table([LabeledValue::new(
                ValueCell::Path(unwritable.path.to_path_buf()),
                unwritable.kind.to_string(),
            )
            .level(Severity::Critical)]),
        )]
    }
}

#[derive(Clone, Copy)]
pub struct CompositorStylingPanel<'model> {
    pub styling: &'model CompositorStylingGroup,
}

impl<'model> PanelNode<'model> for CompositorStylingPanel<'model> {
    type Message = CompositorStylingMessage;
    type Interaction = CompositorStylingMessage;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::CompositorStyling.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(compositor_face(self.styling.rules_file.compositor()))
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let styling = self.styling;
        let corner_radius = (styling.control_support(StylingControl::WindowCornerRadius)
            == CompositorFeatureSupport::Available)
            .then(|| {
                ErasedIndicator(SliderIndicator {
                    slider: &styling.corner_radius,
                    on_control: CompositorStylingMessage::CornerRadius,
                    describe: move |slider: &SliderControl| {
                        styling.styling_card(slider.readout_hover_card())
                    },
                })
                .into()
            });
        let gaps = (styling.control_support(StylingControl::WindowGaps)
            == CompositorFeatureSupport::Available)
            .then(|| {
                ErasedIndicator(SliderIndicator {
                    slider: &styling.gaps,
                    on_control: CompositorStylingMessage::Gaps,
                    describe: move |slider: &SliderControl| {
                        styling.styling_card(slider.readout_hover_card())
                    },
                })
                .into()
            });
        let xray = (styling.control_support(StylingControl::ShellBlurDepth)
            == CompositorFeatureSupport::Available)
            .then(|| {
                ErasedIndicator(ToggleIndicator {
                    toggle: xray_toggle(styling.blur_depth),
                    interaction: CompositorStylingMessage::ToggleXray,
                    card: styling.styling_card(Vec::new()),
                })
                .into()
            });
        let switch_heat = (styling.control_support(StylingControl::SwitchHeatBorders)
            == CompositorFeatureSupport::Available)
            .then(|| {
                ErasedIndicator(ToggleIndicator {
                    toggle: styling.switch_heat.toggle(),
                    interaction: CompositorStylingMessage::ToggleSwitchHeat,
                    card: styling.styling_card(Vec::new()),
                })
                .into()
            });
        [corner_radius, gaps, xray, switch_heat]
            .into_iter()
            .flatten()
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for CompositorStylingPanel<'model> {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::CompositorStyling)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::CompositorStyling.title()),
            status: StatusLook::default(),
        })
    }
}
