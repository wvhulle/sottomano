use sottomano_compositor_model::compositor_styling_model::{
    AppWindowLayout, CompositorStyling, EdgeShadowLook, HeatLevelBorder, ShellBlurDepth,
    StyledSurface, SwitchHeat,
};

use super::{NamespaceMatch, SottomanoRules};

impl From<SottomanoRules> for CompositorStyling {
    fn from(rules: SottomanoRules) -> Self {
        let panel = NamespaceMatch::from(StyledSurface::Panel);
        let defaults = AppWindowLayout::default();
        Self {
            blur_depth: if rules
                .layer_rules
                .into_iter()
                .filter(|rule| rule.matches == panel)
                .flat_map(|rule| rule.background_effects)
                .any(|effect| effect.xray)
            {
                ShellBlurDepth::WallpaperOnly
            } else {
                ShellBlurDepth::WindowsBehind
            },
            layout: AppWindowLayout {
                window_corner_radius_px: rules
                    .window_rules
                    .iter()
                    .filter(|rule| rule.matches.is_none())
                    .find_map(|rule| rule.geometry_corner_radius)
                    .unwrap_or(defaults.window_corner_radius_px),
                gaps_px: rules.layout.gaps,
            },
        }
    }
}

fn two_heat_levels() -> SwitchHeat {
    SwitchHeat::Shown {
        focus_ring_color: "#95e6cb".to_owned(),
        neutral_border_color: "#0b0e14".to_owned(),
        level_borders: vec![
            HeatLevelBorder {
                recent_switches: 2,
                border_color: "#e6b450".to_owned(),
            },
            HeatLevelBorder {
                recent_switches: 3,
                border_color: "#ffb454".to_owned(),
            },
        ],
    }
}

fn styled() -> CompositorStyling {
    CompositorStyling {
        blur_depth: ShellBlurDepth::WallpaperOnly,
        layout: AppWindowLayout {
            window_corner_radius_px: 7.5,
            gaps_px: 5.0,
        },
    }
}

#[test]
fn each_heat_level_is_matched_by_its_anchored_label() {
    let rules = SottomanoRules::styled(styled(), &two_heat_levels(), EdgeShadowLook::default());
    let level_labels: Vec<_> = rules.window_rules[1..]
        .iter()
        .map(|rule| rule.matches.as_ref().unwrap().window_label.as_str())
        .collect();
    assert_eq!(level_labels, ["^sottomano-heat-2$", "^sottomano-heat-3$"]);
}

#[test]
fn heat_level_rule_renders_window_label_matcher() {
    let rendered = SottomanoRules::styled(styled(), &two_heat_levels(), EdgeShadowLook::default())
        .to_kdl_v1()
        .unwrap();
    assert!(rendered.contains("window-label=\"^sottomano-heat-2$\""));
}

#[test]
fn hidden_heat_writes_no_label_matcher_for_upstream_niri() {
    let rendered = SottomanoRules::styled(styled(), &SwitchHeat::Hidden, EdgeShadowLook::default())
        .to_kdl_v1()
        .unwrap();
    assert!(!rendered.contains("window-label="));
}
