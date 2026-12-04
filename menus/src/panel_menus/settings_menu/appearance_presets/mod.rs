use corredo::theming::{FrameStyle, OutlineStyle, OutlineTracing, ShadowCasting, ShadowStyle};
use sottomano_surfaces::{
    desktop_panels::region_reporter::BackdropBlur,
    glyph_icons::phosphor::{Phosphor, Weight},
    shell_theme::shell_layer_appearance::{LayerAppearance, LookComparison, ShellLayer},
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;

use super::panel_settings_group::{PanelGroupFraming, PanelLayout};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShellAppearance {
    pub scheme: ColorMode,
    pub panels: LayerAppearance,
    pub sidebar: LayerAppearance,
    pub overlays: LayerAppearance,
    pub tooltips: LayerAppearance,
    pub menus: LayerAppearance,
    pub panel_layout: PanelLayout,
}

impl Default for ShellAppearance {
    fn default() -> Self {
        Self {
            scheme: ColorMode::Dark,
            panels: ShellLayer::Panels.default_appearance(),
            sidebar: ShellLayer::Sidebar.default_appearance(),
            overlays: ShellLayer::Overlays.default_appearance(),
            tooltips: ShellLayer::Tooltips.default_appearance(),
            menus: ShellLayer::Menus.default_appearance(),
            panel_layout: PanelLayout::default(),
        }
    }
}

impl ShellAppearance {
    #[must_use]
    pub fn layer(&self, shell_layer: ShellLayer) -> LayerAppearance {
        match shell_layer {
            ShellLayer::Panels => self.panels,
            ShellLayer::Sidebar => self.sidebar,
            ShellLayer::Overlays => self.overlays,
            ShellLayer::Tooltips => self.tooltips,
            ShellLayer::Menus => self.menus,
        }
    }

    #[must_use]
    pub fn look_comparison(&self, other: &Self) -> LookComparison {
        let layer_comparisons = [
            self.panels.look_comparison(&other.panels),
            self.sidebar.look_comparison(&other.sidebar),
            self.overlays.look_comparison(&other.overlays),
            self.tooltips.look_comparison(&other.tooltips),
            self.menus.look_comparison(&other.menus),
        ];
        if self.scheme == other.scheme
            && self.panel_layout == other.panel_layout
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
                "dark colours, tinted, blurred panels floating off the screen edge, outlined \
                 disconnected groups"
            }
        }
    }

    #[must_use]
    pub fn applied_to(self, current: ShellAppearance) -> ShellAppearance {
        let shaped = self.shaped_layers(current);
        ShellAppearance {
            sidebar: LayerAppearance {
                frame: FrameStyle {
                    shadow: ShadowStyle {
                        casting: ShadowCasting::Cast,
                        ..shaped.sidebar.frame.shadow
                    },
                    ..shaped.sidebar.frame
                },
                backdrop_blur: BackdropBlur::Blurred,
            },
            overlays: LayerAppearance {
                backdrop_blur: BackdropBlur::Blurred,
                ..shaped.overlays
            },
            tooltips: LayerAppearance {
                backdrop_blur: BackdropBlur::Blurred,
                ..shaped.tooltips
            },
            menus: LayerAppearance {
                frame: FrameStyle {
                    outline: OutlineStyle {
                        tracing: OutlineTracing::Omitted,
                        ..shaped.menus.frame.outline
                    },
                    ..shaped.menus.frame
                },
                backdrop_blur: BackdropBlur::Blurred,
            },
            ..shaped
        }
    }

    fn shaped_layers(self, current: ShellAppearance) -> ShellAppearance {
        let baseline = ShellAppearance::default();
        let with_opacity = |layer: LayerAppearance, opacity: f32| LayerAppearance {
            frame: FrameStyle {
                opacity,
                ..layer.frame
            },
            ..layer
        };
        match self {
            Self::ClearDark => {
                let cleared = |layer: LayerAppearance| LayerAppearance {
                    frame: FrameStyle {
                        opacity: 0.0,
                        shadow: ShadowStyle {
                            casting: ShadowCasting::Omitted,
                            ..layer.frame.shadow
                        },
                        ..layer.frame
                    },
                    ..layer
                };
                let panels = cleared(baseline.panels);
                let sidebar = cleared(baseline.sidebar);
                ShellAppearance {
                    scheme: ColorMode::Dark,
                    panels: LayerAppearance {
                        frame: FrameStyle {
                            outline: OutlineStyle {
                                tracing: OutlineTracing::Omitted,
                                ..panels.frame.outline
                            },
                            ..panels.frame
                        },
                        backdrop_blur: BackdropBlur::Clear,
                    },
                    sidebar: LayerAppearance {
                        frame: FrameStyle {
                            opacity: 0.55,
                            outline: OutlineStyle {
                                tracing: OutlineTracing::Drawn,
                                ..sidebar.frame.outline
                            },
                            ..sidebar.frame
                        },
                        ..sidebar
                    },
                    overlays: with_opacity(baseline.overlays, 0.75),
                    tooltips: with_opacity(baseline.tooltips, 0.75),
                    menus: with_opacity(baseline.menus, 0.75),
                    panel_layout: PanelLayout {
                        group_framing: PanelGroupFraming::Joined,
                        float_offset_px: 0.0,
                        ..current.panel_layout
                    },
                }
            }
            Self::BrightOffice => {
                let solid = |layer: LayerAppearance| LayerAppearance {
                    backdrop_blur: BackdropBlur::Clear,
                    ..with_opacity(layer, 0.95)
                };
                ShellAppearance {
                    scheme: ColorMode::Light,
                    panels: solid(baseline.panels),
                    sidebar: solid(baseline.sidebar),
                    overlays: solid(baseline.overlays),
                    tooltips: solid(baseline.tooltips),
                    menus: solid(baseline.menus),
                    panel_layout: PanelLayout {
                        group_framing: PanelGroupFraming::Joined,
                        float_offset_px: 0.0,
                        ..current.panel_layout
                    },
                }
            }
            Self::FrostedDark => {
                let frosted = |layer: LayerAppearance, opacity: f32| LayerAppearance {
                    backdrop_blur: BackdropBlur::Blurred,
                    ..with_opacity(layer, opacity)
                };
                ShellAppearance {
                    scheme: ColorMode::Dark,
                    panels: frosted(baseline.panels, 0.8),
                    sidebar: frosted(baseline.sidebar, 0.9),
                    overlays: frosted(baseline.overlays, 0.7),
                    tooltips: frosted(baseline.tooltips, 0.7),
                    menus: frosted(baseline.menus, 0.7),
                    panel_layout: PanelLayout {
                        group_framing: PanelGroupFraming::Joined,
                        float_offset_px: 0.0,
                        ..current.panel_layout
                    },
                }
            }
            Self::FloatingGlass => floating_glass(current),
        }
    }
}

fn floating_glass(current: ShellAppearance) -> ShellAppearance {
    let baseline = ShellAppearance::default();
    let frosted = |layer: LayerAppearance| LayerAppearance {
        backdrop_blur: BackdropBlur::Blurred,
        frame: FrameStyle {
            opacity: 0.8,
            ..layer.frame
        },
    };
    let panels = frosted(baseline.panels);
    ShellAppearance {
        scheme: ColorMode::Dark,
        panels: LayerAppearance {
            frame: FrameStyle {
                outline: OutlineStyle {
                    tracing: OutlineTracing::Drawn,
                    ..panels.frame.outline
                },
                ..panels.frame
            },
            ..panels
        },
        sidebar: frosted(baseline.sidebar),
        overlays: frosted(baseline.overlays),
        tooltips: frosted(baseline.tooltips),
        menus: frosted(baseline.menus),
        panel_layout: PanelLayout {
            group_framing: PanelGroupFraming::Disconnected,
            float_offset_px: 12.0,
            ..current.panel_layout
        },
    }
}

#[cfg(test)]
mod appearance_presets_tests;
