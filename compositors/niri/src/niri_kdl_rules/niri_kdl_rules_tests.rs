use sottomano_compositor_model::compositor_styling_model::{
    AppWindowLayout, CompositorStyling, EdgeShadowLook, HeatedWindow, ShellBlurDepth,
    StyledSurface, SwitchHeat,
};

use super::{NamespaceMatch, SottomanoRules, WindowAppId};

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

fn heated_terminal_titled(title: &str) -> SwitchHeat {
    SwitchHeat::Shown {
        focus_ring_color: "#95e6cb".to_owned(),
        neutral_border_color: "#0b0e14".to_owned(),
        windows: HeatedWindow::titled(
            WindowAppId::Reported("kitty".to_owned()),
            title,
            "#ffb454".to_owned(),
        )
        .into_iter()
        .collect(),
    }
}

fn heated_terminal() -> SwitchHeat {
    heated_terminal_titled("nvim (main) \"notes\".md")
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
fn a_heated_window_is_matched_by_its_escaped_title() {
    let rules = SottomanoRules::styled(styled(), &heated_terminal(), EdgeShadowLook::default());
    let heated_match = rules.window_rules[1].matches.as_ref().unwrap();
    assert_eq!(heated_match.app_id.as_deref(), Some("^kitty$"));
    assert_eq!(heated_match.title, "^\\W*nvim \\(main\\) \"notes\"\\.md$");
}

#[test]
fn a_spinning_status_prefix_keeps_the_same_rule() {
    assert_eq!(
        heated_terminal_titled("✳ enable-flash-attention"),
        heated_terminal_titled("◐ enable-flash-attention")
    );
}
