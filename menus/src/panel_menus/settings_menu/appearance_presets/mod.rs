use corredo::theming::{FrameStyle, OutlineTracing, ShadowCasting};
use sottomano_compositor_model::compositor_styling_model::EdgeShadowVisibility;
use sottomano_surfaces::{
    desktop_panels::region_reporter::BackdropBlur,
    glyph_icons::phosphor::{Phosphor, Weight},
    shell_theme::shell_layer_appearance::{LayerAppearance, LookComparison, ShellLayer},
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;

use super::{
    panel_settings_group::{PanelGroupFraming, PanelLayout},
    screen_edge_group::sqlite_screen_edge_shadow::StoredScreenEdgeShadow,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShellAppearance {
    pub scheme: ColorMode,
    pub panels: LayerAppearance,
    pub sidebar: LayerAppearance,
    pub notifications: LayerAppearance,
    pub tooltips: LayerAppearance,
    pub menus: LayerAppearance,
    pub panel_layout: PanelLayout,
    pub screen_edge_shadow: StoredScreenEdgeShadow,
}

impl Default for ShellAppearance {
    fn default() -> Self {
        Self {
            scheme: ColorMode::Dark,
            panels: ShellLayer::Panels.default_appearance(),
            sidebar: ShellLayer::Sidebar.default_appearance(),
            notifications: ShellLayer::Notifications.default_appearance(),
            tooltips: ShellLayer::Tooltips.default_appearance(),
            menus: ShellLayer::Menus.default_appearance(),
            panel_layout: PanelLayout::default(),
            screen_edge_shadow: StoredScreenEdgeShadow::default(),
        }
    }
}

impl ShellAppearance {
    #[must_use]
    pub fn layer(&self, shell_layer: ShellLayer) -> LayerAppearance {
        match shell_layer {
            ShellLayer::Panels => self.panels,
            ShellLayer::Sidebar => self.sidebar,
            ShellLayer::Notifications => self.notifications,
            ShellLayer::Tooltips => self.tooltips,
            ShellLayer::Menus => self.menus,
        }
    }

    #[must_use]
    pub fn look_comparison(&self, other: &Self) -> LookComparison {
        let layer_comparisons = [
            self.panels.look_comparison(&other.panels),
            self.sidebar.look_comparison(&other.sidebar),
            self.notifications.look_comparison(&other.notifications),
            self.tooltips.look_comparison(&other.tooltips),
            self.menus.look_comparison(&other.menus),
        ];
        if self.scheme == other.scheme
            && self.panel_layout == other.panel_layout
            && self.screen_edge_shadow == other.screen_edge_shadow
            && layer_comparisons
                .iter()
                .all(|layer_comparison| *layer_comparison == LookComparison::Matching)
        {
            LookComparison::Matching
        } else {
            LookComparison::Differing
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearancePreset {
    ClearDark,
    BrightOffice,
    FrostedDark,
    FloatingGlass,
}

impl AppearancePreset {
    pub const ALL: [Self; 4] = [
        Self::ClearDark,
        Self::FrostedDark,
        Self::FloatingGlass,
        Self::BrightOffice,
    ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::ClearDark => "Clear dark",
            Self::BrightOffice => "Bright office",
            Self::FrostedDark => "Frosted dark",
            Self::FloatingGlass => "Floating glass",
        }
    }

    #[must_use]
    pub fn icon(self) -> Phosphor {
        match self {
            Self::ClearDark => Phosphor::Moon(Weight::Regular),
            Self::BrightOffice => Phosphor::Buildings(Weight::Regular),
            Self::FrostedDark => Phosphor::Snowflake(Weight::Regular),
            Self::FloatingGlass => Phosphor::Sparkle(Weight::Regular),
        }
    }

    #[must_use]
    pub fn press_does(self) -> &'static str {
        match self {
            Self::ClearDark => "switch to the clear dark look",
            Self::BrightOffice => "switch to the bright office look",
            Self::FrostedDark => "switch to the frosted dark look",
            Self::FloatingGlass => "switch to the floating glass look",
        }
    }

    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::ClearDark => {
                "dark colours, see-through panels without outline, blur or shadow; a frosted, \
                 outlined sidebar with shadow"
            }
            Self::BrightOffice => {
                "light colours, nearly opaque panels without blur, blurred tooltips and sidebar"
            }
            Self::FrostedDark => "dark colours, translucent panels frosted with blur",
            Self::FloatingGlass => {
                "dark colours, glassy blurred panels and notifications floating off the screen \
                 edge, outlined disconnected groups, no screen edge shadow"
            }
        }
    }

    #[must_use]
    pub fn applied_to(self, current: ShellAppearance) -> ShellAppearance {
        match self {
            Self::ClearDark => clear_dark_look(current.panel_layout),
            Self::BrightOffice => bright_office_look(current.panel_layout),
            Self::FrostedDark => frosted_dark_look(current.panel_layout),
            Self::FloatingGlass => floating_glass_look(current.panel_layout),
        }
    }
}

fn clear_dark_look(current_layout: PanelLayout) -> ShellAppearance {
    let baseline = ShellAppearance::default();
    ShellAppearance {
        scheme: ColorMode::Dark,
        panels: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.0,
                shadow_casting: ShadowCasting::Omitted,
                outline_tracing: OutlineTracing::Omitted,
                ..baseline.panels.frame
            },
            backdrop_blur: BackdropBlur::Clear,
        },
        sidebar: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.55,
                ..baseline.sidebar.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        notifications: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.75,
                ..baseline.notifications.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        tooltips: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.75,
                ..baseline.tooltips.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        menus: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.75,
                outline_tracing: OutlineTracing::Omitted,
                ..baseline.menus.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        panel_layout: PanelLayout {
            group_framing: PanelGroupFraming::Joined,
            float_offset_px: 0.0,
            ..current_layout
        },
        screen_edge_shadow: baseline.screen_edge_shadow,
    }
}

fn bright_office_look(current_layout: PanelLayout) -> ShellAppearance {
    let baseline = ShellAppearance::default();
    ShellAppearance {
        scheme: ColorMode::Light,
        panels: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.95,
                ..baseline.panels.frame
            },
            backdrop_blur: BackdropBlur::Clear,
        },
        sidebar: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.95,
                ..baseline.sidebar.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        notifications: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.95,
                ..baseline.notifications.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        tooltips: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.95,
                ..baseline.tooltips.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        menus: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.95,
                outline_tracing: OutlineTracing::Omitted,
                ..baseline.menus.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        panel_layout: PanelLayout {
            group_framing: PanelGroupFraming::Joined,
            float_offset_px: 0.0,
            ..current_layout
        },
        screen_edge_shadow: baseline.screen_edge_shadow,
    }
}

fn frosted_dark_look(current_layout: PanelLayout) -> ShellAppearance {
    let baseline = ShellAppearance::default();
    ShellAppearance {
        scheme: ColorMode::Dark,
        panels: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.8,
                ..baseline.panels.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        sidebar: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.9,
                ..baseline.sidebar.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        notifications: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.7,
                ..baseline.notifications.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        tooltips: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.7,
                ..baseline.tooltips.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        menus: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.7,
                outline_tracing: OutlineTracing::Omitted,
                ..baseline.menus.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        panel_layout: PanelLayout {
            group_framing: PanelGroupFraming::Joined,
            float_offset_px: 0.0,
            ..current_layout
        },
        screen_edge_shadow: baseline.screen_edge_shadow,
    }
}

fn floating_glass_look(current_layout: PanelLayout) -> ShellAppearance {
    let baseline = ShellAppearance::default();
    ShellAppearance {
        scheme: ColorMode::Dark,
        panels: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.3,
                outline_tracing: OutlineTracing::Drawn,
                ..baseline.panels.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        sidebar: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.8,
                ..baseline.sidebar.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        notifications: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.3,
                ..baseline.notifications.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        tooltips: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.8,
                ..baseline.tooltips.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        menus: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.8,
                outline_tracing: OutlineTracing::Omitted,
                ..baseline.menus.frame
            },
            backdrop_blur: BackdropBlur::Blurred,
        },
        panel_layout: PanelLayout {
            group_framing: PanelGroupFraming::Disconnected,
            float_offset_px: 12.0,
            ..current_layout
        },
        screen_edge_shadow: StoredScreenEdgeShadow {
            visibility: EdgeShadowVisibility::Hidden,
            ..baseline.screen_edge_shadow
        },
    }
}

#[cfg(test)]
mod appearance_presets_tests;
