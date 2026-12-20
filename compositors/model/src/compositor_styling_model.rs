use std::{collections::BTreeSet, ops::RangeInclusive};

use sottomano_panel_proxy::bus_contract::{
    BUS_NAME, PANEL_MENU_HINTS_INTERFACE, PANEL_MENU_HINTS_PATH,
};
pub use sottomano_toml_config::group_menus::MenuHintTrigger;
use sottomano_toml_config::screen_edges::Position;

use crate::compositor_backend::{CompositorBackend, CompositorFeatureSupport};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppWindowLayout {
    pub window_corner_radius_px: f32,
    pub gaps_px: f32,
}

impl Default for AppWindowLayout {
    fn default() -> Self {
        Self {
            window_corner_radius_px: 0.0,
            gaps_px: 16.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ShellBlurDepth {
    #[default]
    WindowsBehind,
    WallpaperOnly,
}

impl ShellBlurDepth {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            ShellBlurDepth::WindowsBehind => ShellBlurDepth::WallpaperOnly,
            ShellBlurDepth::WallpaperOnly => ShellBlurDepth::WindowsBehind,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CompositorStyling {
    pub blur_depth: ShellBlurDepth,
    pub layout: AppWindowLayout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyledSurface {
    Panel,
    NotificationToasts,
    Backdrop(Position),
}

impl StyledSurface {
    pub const ALL: [Self; 4] = [
        Self::Panel,
        Self::NotificationToasts,
        Self::Backdrop(Position::Top),
        Self::Backdrop(Position::Bottom),
    ];

    #[must_use]
    pub fn namespace(self) -> &'static str {
        match self {
            Self::Panel => "sottomano-panel",
            Self::NotificationToasts => "sottomano-notification-toasts",
            Self::Backdrop(Position::Top) => "sottomano-backdrop-top",
            Self::Backdrop(Position::Bottom) => "sottomano-backdrop-bottom",
            Self::Backdrop(Position::Left) => "sottomano-backdrop-left",
        }
    }
}

const SWITCH_HEAT_TAG_PREFIX: &str = "sottomano-heat-";

#[must_use]
pub fn switch_heat_tag(recent_switches: usize) -> String {
    format!("{SWITCH_HEAT_TAG_PREFIX}{recent_switches}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowHeat {
    Cold,
    Heated { recent_switches: usize },
}

impl WindowHeat {
    #[must_use]
    pub fn retagged(self, window_tags: &BTreeSet<String>) -> BTreeSet<String> {
        let tags_without_heat = window_tags
            .iter()
            .filter(|tag| !tag.starts_with(SWITCH_HEAT_TAG_PREFIX))
            .cloned();
        match self {
            Self::Cold => tags_without_heat.collect(),
            Self::Heated { recent_switches } => tags_without_heat
                .chain([switch_heat_tag(recent_switches)])
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeatLevelBorder {
    pub recent_switches: usize,
    pub border_color: String,
}

impl HeatLevelBorder {
    #[must_use]
    pub fn window_tag(&self) -> String {
        switch_heat_tag(self.recent_switches)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SwitchHeat {
    #[default]
    Hidden,
    Shown {
        focus_ring_color: String,
        neutral_border_color: String,
        level_borders: Vec<HeatLevelBorder>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeShadowRendering {
    CompositorShadow,
    SelfDrawnFalloff,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeShadowGeometry {
    pub softness_px: f32,
    pub spread_px: f32,
    pub alpha: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EdgeShadowTint {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EdgeShadowVisibility {
    #[default]
    Shown,
    Hidden,
}

impl EdgeShadowVisibility {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Shown => Self::Hidden,
            Self::Hidden => Self::Shown,
        }
    }
}

const SPREAD_SHARE_OF_REACH: f32 = 1.0 / 7.0;

const SOFTNESS_SHARE_OF_REACH: f32 = 4.0 / 7.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeShadowShape {
    pub opacity: f32,
    pub reach_px: f32,
}

impl EdgeShadowShape {
    pub const OPACITY_RANGE: RangeInclusive<f32> = 0.0..=1.0;
    pub const REACH_RANGE_PX: RangeInclusive<f32> = 20.0..=150.0;

    #[must_use]
    pub fn geometry(self) -> EdgeShadowGeometry {
        let opacity = self
            .opacity
            .clamp(*Self::OPACITY_RANGE.start(), *Self::OPACITY_RANGE.end());
        EdgeShadowGeometry {
            softness_px: self.reach_px * SOFTNESS_SHARE_OF_REACH,
            spread_px: self.reach_px * SPREAD_SHARE_OF_REACH,
            alpha: (opacity * f32::from(u8::MAX)).round() as u8,
        }
    }
}

impl Default for EdgeShadowShape {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            reach_px: 70.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EdgeShadowLook {
    pub visibility: EdgeShadowVisibility,
    pub shape: EdgeShadowShape,
    pub tint: EdgeShadowTint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StylingControl {
    WindowCornerRadius,
    WindowGaps,
    ShellBlurDepth,
    SwitchHeatBorders,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompositorRulesRendering {
    pub styling: CompositorStyling,
    pub switch_heat: SwitchHeat,
    pub edge_shadow_look: EdgeShadowLook,
    pub modifier_bind_support: ModifierBindSupport,
    pub hint_trigger: MenuHintTrigger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModifierBindSupport {
    ChordOnly,
    #[default]
    PressAndRelease,
}

pub const MENU_HINTS_SHOW: [&str; 7] = [
    "busctl",
    "--user",
    "call",
    BUS_NAME,
    PANEL_MENU_HINTS_PATH,
    PANEL_MENU_HINTS_INTERFACE,
    "Show",
];
pub const MENU_HINTS_HIDE: [&str; 7] = [
    "busctl",
    "--user",
    "call",
    BUS_NAME,
    PANEL_MENU_HINTS_PATH,
    PANEL_MENU_HINTS_INTERFACE,
    "Hide",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StylingControlSupport {
    pub window_corner_radius: CompositorFeatureSupport,
    pub window_gaps: CompositorFeatureSupport,
    pub shell_blur_depth: CompositorFeatureSupport,
    pub switch_heat_borders: CompositorFeatureSupport,
}

impl StylingControlSupport {
    #[must_use]
    pub fn support(&self, control: StylingControl) -> CompositorFeatureSupport {
        match control {
            StylingControl::WindowCornerRadius => self.window_corner_radius,
            StylingControl::WindowGaps => self.window_gaps,
            StylingControl::ShellBlurDepth => self.shell_blur_depth,
            StylingControl::SwitchHeatBorders => self.switch_heat_borders,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompositorStylingFacts {
    pub display_name: &'static str,
    pub rules_file_name: &'static str,
    pub control_support: StylingControlSupport,
}

impl<Backend: CompositorBackend> From<&Backend> for CompositorStylingFacts {
    fn from(backend: &Backend) -> Self {
        Self {
            display_name: backend.display_name(),
            rules_file_name: backend.rules_file_name(),
            control_support: StylingControlSupport {
                window_corner_radius: backend.styling_support(StylingControl::WindowCornerRadius),
                window_gaps: backend.styling_support(StylingControl::WindowGaps),
                shell_blur_depth: backend.styling_support(StylingControl::ShellBlurDepth),
                switch_heat_borders: backend.styling_support(StylingControl::SwitchHeatBorders),
            },
        }
    }
}
