use std::ops::RangeInclusive;

use sottomano_toml_config::screen_edges::Position;

use crate::compositor_window_facts::WindowAppId;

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

#[must_use]
pub fn title_without_status_prefix(title: &str) -> &str {
    title.trim_start_matches(|character: char| !character.is_alphanumeric())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeatedWindow {
    pub app_id: WindowAppId,
    pub title_without_status_prefix: String,
    pub border_color: String,
}

impl HeatedWindow {
    #[must_use]
    pub fn titled(app_id: WindowAppId, title: &str, border_color: String) -> Option<Self> {
        let title_without_status_prefix = title_without_status_prefix(title);
        (!title_without_status_prefix.is_empty()).then(|| Self {
            app_id,
            title_without_status_prefix: title_without_status_prefix.to_owned(),
            border_color,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SwitchHeat {
    #[default]
    Hidden,
    Shown {
        focus_ring_color: String,
        neutral_border_color: String,
        windows: Vec<HeatedWindow>,
    },
}

impl SwitchHeat {
    #[must_use]
    pub fn heated_windows(&self) -> &[HeatedWindow] {
        match self {
            Self::Hidden => &[],
            Self::Shown { windows, .. } => windows,
        }
    }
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

#[must_use]
pub fn escaped_for_regex(literal: &str) -> String {
    literal
        .chars()
        .filter(|character| !character.is_control())
        .flat_map(|character| {
            let metacharacter = "\\.+*?()|[]{}^$#&-~".contains(character);
            metacharacter.then_some('\\').into_iter().chain([character])
        })
        .collect()
}
