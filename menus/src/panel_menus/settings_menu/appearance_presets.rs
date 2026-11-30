use corredo::theming::{FrameStyle, OutlineStyle, OutlineTracing, ShadowCasting, ShadowStyle};
use sottomano_surfaces::{
    desktop_panels::region_reporter::BackdropBlur,
    glyph_icons::phosphor::{Phosphor, Weight},
    shell_theme::shell_layer_appearance::{LayerAppearance, LookComparison, ShellLayer},
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShellAppearance {
    pub scheme: ColorMode,
    pub panels: LayerAppearance,
    pub sidebar: LayerAppearance,
    pub overlays: LayerAppearance,
    pub tooltips: LayerAppearance,
    pub menus: LayerAppearance,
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
}

impl AppearancePreset {
    pub const ALL: [Self; 3] = [Self::ClearDark, Self::FrostedDark, Self::BrightOffice];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::ClearDark => "Clear dark",
            Self::BrightOffice => "Bright office",
            Self::FrostedDark => "Frosted dark",
        }
    }

    #[must_use]
    pub fn icon(self) -> Phosphor {
        match self {
            Self::ClearDark => Phosphor::Moon(Weight::Regular),
            Self::BrightOffice => Phosphor::Buildings(Weight::Regular),
            Self::FrostedDark => Phosphor::Snowflake(Weight::Regular),
        }
    }

    #[must_use]
    pub fn press_does(self) -> &'static str {
        match self {
            Self::ClearDark => "switch to the clear dark look",
            Self::BrightOffice => "switch to the bright office look",
            Self::FrostedDark => "switch to the frosted dark look",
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
                let panels = cleared(current.panels);
                let sidebar = cleared(current.sidebar);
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
                    overlays: with_opacity(current.overlays, 0.75),
                    tooltips: with_opacity(current.tooltips, 0.75),
                    menus: with_opacity(current.menus, 0.75),
                }
            }
            Self::BrightOffice => {
                let solid = |layer: LayerAppearance| LayerAppearance {
                    backdrop_blur: BackdropBlur::Clear,
                    ..with_opacity(layer, 0.95)
                };
                ShellAppearance {
                    scheme: ColorMode::Light,
                    panels: solid(current.panels),
                    sidebar: solid(current.sidebar),
                    overlays: solid(current.overlays),
                    tooltips: solid(current.tooltips),
                    menus: solid(current.menus),
                }
            }
            Self::FrostedDark => {
                let frosted = |layer: LayerAppearance, opacity: f32| LayerAppearance {
                    backdrop_blur: BackdropBlur::Blurred,
                    ..with_opacity(layer, opacity)
                };
                ShellAppearance {
                    scheme: ColorMode::Dark,
                    panels: frosted(current.panels, 0.8),
                    sidebar: frosted(current.sidebar, 0.9),
                    overlays: frosted(current.overlays, 0.7),
                    tooltips: frosted(current.tooltips, 0.7),
                    menus: frosted(current.menus, 0.7),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use corredo::theming::{FrameStyle, ShadowCasting, ShadowStyle};
    use sottomano_surfaces::{
        desktop_panels::region_reporter::BackdropBlur,
        shell_theme::shell_layer_appearance::{LayerAppearance, LookComparison},
    };

    use super::{AppearancePreset, ShellAppearance};

    #[test]
    fn every_preset_blurs_and_shadows_the_sidebar() {
        let plain_sidebar = ShellAppearance {
            sidebar: LayerAppearance {
                frame: FrameStyle {
                    shadow: ShadowStyle {
                        casting: ShadowCasting::Omitted,
                        ..ShellAppearance::default().sidebar.frame.shadow
                    },
                    ..ShellAppearance::default().sidebar.frame
                },
                backdrop_blur: BackdropBlur::Clear,
            },
            ..ShellAppearance::default()
        };
        for preset in AppearancePreset::ALL {
            let applied = preset.applied_to(plain_sidebar);
            assert_eq!(
                applied.sidebar.backdrop_blur,
                BackdropBlur::Blurred,
                "{preset:?}"
            );
            assert_eq!(
                applied.sidebar.frame.shadow.casting,
                ShadowCasting::Cast,
                "{preset:?}"
            );
        }
    }

    #[test]
    fn every_preset_blurs_behind_tooltips() {
        let unblurred = ShellAppearance {
            tooltips: LayerAppearance {
                backdrop_blur: BackdropBlur::Clear,
                ..ShellAppearance::default().tooltips
            },
            ..ShellAppearance::default()
        };
        for preset in AppearancePreset::ALL {
            assert_eq!(
                preset.applied_to(unblurred).tooltips.backdrop_blur,
                BackdropBlur::Blurred,
                "{preset:?}"
            );
        }
    }

    #[test]
    fn every_preset_is_shown_once_applied() {
        for preset in AppearancePreset::ALL {
            let applied = preset.applied_to(ShellAppearance::default());
            assert_eq!(
                preset.applied_to(applied).look_comparison(&applied),
                LookComparison::Matching,
                "{preset:?}"
            );
        }
    }

    #[test]
    fn only_the_applied_preset_is_shown() {
        let office = AppearancePreset::BrightOffice.applied_to(ShellAppearance::default());
        assert_eq!(
            AppearancePreset::ClearDark
                .applied_to(office)
                .look_comparison(&office),
            LookComparison::Differing
        );
        assert_eq!(
            AppearancePreset::FrostedDark
                .applied_to(office)
                .look_comparison(&office),
            LookComparison::Differing
        );
    }
}
