use club_kdl::{KdlDeserialize, KdlSerialize};
use sottomano_compositor_model::compositor_styling_model::{
    CompositorStyling, EdgeShadowLook, EdgeShadowVisibility, HeatLevelBorder, Position,
    ShellBlurDepth, StyledSurface, SwitchHeat,
};

#[derive(Debug, PartialEq, KdlDeserialize, KdlSerialize)]
#[kdl(document)]
pub(crate) struct SottomanoRules {
    #[kdl(children)]
    layer_rules: Vec<LayerRule>,
    #[kdl(child)]
    layout: LayoutSection,
    #[kdl(children)]
    window_rules: Vec<WindowRule>,
}

impl SottomanoRules {
    pub(crate) fn to_kdl_v1(&self) -> club_kdl::Result<String> {
        let mut document = club_kdl::to_kdl_document(self)?;
        document.autoformat();
        document.ensure_v1();
        Ok(document.to_string())
    }
}

#[derive(Debug, PartialEq, KdlDeserialize, KdlSerialize)]
#[kdl(name = "layer-rule")]
struct LayerRule {
    #[kdl(child)]
    matches: NamespaceMatch,
    #[kdl(children)]
    background_effects: Vec<BackgroundEffect>,
    #[kdl(children)]
    shadows: Vec<BackdropShadow>,
}

#[derive(Debug, PartialEq, KdlDeserialize, KdlSerialize)]
#[kdl(name = "match")]
struct NamespaceMatch {
    #[kdl(property)]
    namespace: String,
}

impl From<StyledSurface> for NamespaceMatch {
    fn from(surface: StyledSurface) -> Self {
        Self {
            namespace: format!("^{}$", surface.namespace()),
        }
    }
}

#[derive(Debug, PartialEq, KdlDeserialize, KdlSerialize)]
#[kdl(name = "background-effect")]
struct BackgroundEffect {
    #[kdl(child, unwrap_arg)]
    blur: bool,
    #[kdl(child, unwrap_arg)]
    xray: bool,
}

#[derive(Debug, PartialEq, KdlDeserialize, KdlSerialize)]
#[kdl(name = "shadow")]
struct BackdropShadow {
    #[kdl(child)]
    on: SwitchedOn,
    #[kdl(child, unwrap_arg)]
    softness: i64,
    #[kdl(child, unwrap_arg)]
    spread: i64,
    #[kdl(child, unwrap_arg)]
    color: String,
    #[kdl(child)]
    offset: ShadowOffset,
}

impl BackdropShadow {
    fn shown_while_visible(edge_shadow_look: EdgeShadowLook) -> Vec<Self> {
        match edge_shadow_look.visibility {
            EdgeShadowVisibility::Hidden => Vec::new(),
            EdgeShadowVisibility::Shown => vec![Self::from(edge_shadow_look)],
        }
    }
}

impl From<EdgeShadowLook> for BackdropShadow {
    fn from(edge_shadow_look: EdgeShadowLook) -> Self {
        let geometry = edge_shadow_look.shape.geometry();
        let tint = edge_shadow_look.tint;
        Self {
            on: SwitchedOn {},
            softness: geometry.softness_px.round() as i64,
            spread: geometry.spread_px.round() as i64,
            color: format!(
                "#{:02x}{:02x}{:02x}{:02x}",
                tint.red, tint.green, tint.blue, geometry.alpha
            ),
            offset: ShadowOffset { x: 0, y: 0 },
        }
    }
}

#[derive(Debug, PartialEq, KdlDeserialize, KdlSerialize)]
#[kdl(name = "on")]
struct SwitchedOn {}

#[derive(Debug, PartialEq, KdlDeserialize, KdlSerialize)]
#[kdl(name = "offset")]
struct ShadowOffset {
    #[kdl(property)]
    x: i64,
    #[kdl(property)]
    y: i64,
}

#[derive(Debug, PartialEq, KdlDeserialize, KdlSerialize)]
#[kdl(name = "layout")]
struct LayoutSection {
    #[kdl(child, unwrap_arg)]
    gaps: f32,
}

#[derive(Debug, PartialEq, KdlDeserialize, KdlSerialize)]
#[kdl(name = "window-rule")]
struct WindowRule {
    #[kdl(child)]
    matches: Option<WindowLabelMatch>,
    #[kdl(child(name = "geometry-corner-radius"), unwrap_arg)]
    geometry_corner_radius: Option<f32>,
    #[kdl(child(name = "clip-to-geometry"), unwrap_arg)]
    clip_to_geometry: Option<bool>,
    #[kdl(child)]
    focus_ring: Option<FocusRing>,
    #[kdl(child)]
    border: Option<UniformBorder>,
}

#[derive(Debug, PartialEq, KdlDeserialize, KdlSerialize)]
#[kdl(name = "focus-ring")]
struct FocusRing {
    #[kdl(child)]
    on: SwitchedOn,
    #[kdl(child(name = "active-color"), unwrap_arg)]
    active_color: String,
}

#[derive(Debug, PartialEq, KdlDeserialize, KdlSerialize)]
#[kdl(name = "match")]
struct WindowLabelMatch {
    #[kdl(property(rename = "window-label"))]
    window_label: String,
}

#[derive(Debug, PartialEq, KdlDeserialize, KdlSerialize)]
#[kdl(name = "border")]
struct UniformBorder {
    #[kdl(child(name = "active-color"), unwrap_arg)]
    active_color: String,
    #[kdl(child(name = "inactive-color"), unwrap_arg)]
    inactive_color: String,
}

impl UniformBorder {
    fn colored(color: &str) -> Self {
        Self {
            active_color: color.to_owned(),
            inactive_color: color.to_owned(),
        }
    }
}

impl FocusRing {
    fn while_heat_shown(switch_heat: &SwitchHeat) -> Option<Self> {
        match switch_heat {
            SwitchHeat::Hidden => None,
            SwitchHeat::Shown {
                focus_ring_color, ..
            } => Some(FocusRing {
                on: SwitchedOn {},
                active_color: focus_ring_color.clone(),
            }),
        }
    }
}

impl UniformBorder {
    fn neutral_while_heat_shown(switch_heat: &SwitchHeat) -> Option<Self> {
        match switch_heat {
            SwitchHeat::Hidden => None,
            SwitchHeat::Shown {
                neutral_border_color,
                ..
            } => Some(UniformBorder::colored(neutral_border_color)),
        }
    }
}

impl LayerRule {
    fn styled(
        surface: StyledSurface,
        styling: CompositorStyling,
        edge_shadow_look: EdgeShadowLook,
    ) -> Self {
        let matches = NamespaceMatch::from(surface);
        match surface {
            StyledSurface::Backdrop(_) => LayerRule {
                matches,
                background_effects: Vec::new(),
                shadows: BackdropShadow::shown_while_visible(edge_shadow_look),
            },
            StyledSurface::Panel | StyledSurface::NotificationToasts => LayerRule {
                matches,
                background_effects: vec![BackgroundEffect {
                    blur: true,
                    xray: styling.blur_depth == ShellBlurDepth::WallpaperOnly,
                }],
                shadows: Vec::new(),
            },
        }
    }
}

impl From<&HeatLevelBorder> for WindowRule {
    fn from(level_border: &HeatLevelBorder) -> Self {
        Self {
            matches: Some(WindowLabelMatch {
                window_label: format!("^{}$", level_border.window_tag()),
            }),
            geometry_corner_radius: None,
            clip_to_geometry: None,
            focus_ring: None,
            border: Some(UniformBorder::colored(&level_border.border_color)),
        }
    }
}

impl WindowRule {
    fn per_heat_level(switch_heat: &SwitchHeat) -> Vec<Self> {
        match switch_heat {
            SwitchHeat::Hidden => Vec::new(),
            SwitchHeat::Shown { level_borders, .. } => {
                level_borders.iter().map(WindowRule::from).collect()
            }
        }
    }
}

impl SottomanoRules {
    pub(crate) fn styled(
        styling: CompositorStyling,
        switch_heat: &SwitchHeat,
        edge_shadow_look: EdgeShadowLook,
    ) -> Self {
        let every_window_rule = WindowRule {
            matches: None,
            geometry_corner_radius: Some(styling.layout.window_corner_radius_px),
            clip_to_geometry: Some(true),
            focus_ring: FocusRing::while_heat_shown(switch_heat),
            border: UniformBorder::neutral_while_heat_shown(switch_heat),
        };
        Self {
            layer_rules: [
                StyledSurface::Panel,
                StyledSurface::NotificationToasts,
                StyledSurface::Backdrop(Position::Top),
                StyledSurface::Backdrop(Position::Bottom),
            ]
            .into_iter()
            .map(|surface| LayerRule::styled(surface, styling, edge_shadow_look))
            .collect(),
            layout: LayoutSection {
                gaps: styling.layout.gaps_px,
            },
            window_rules: [every_window_rule]
                .into_iter()
                .chain(WindowRule::per_heat_level(switch_heat))
                .collect(),
        }
    }
}

#[cfg(test)]
mod niri_kdl_rules_tests;
