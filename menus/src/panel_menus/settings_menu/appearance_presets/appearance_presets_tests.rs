use corredo::theming::{FrameStyle, OutlineTracing, ShadowCasting};
use sottomano_compositor_model::compositor_styling_model::EdgeShadowVisibility;
use sottomano_surfaces::{
    desktop_panels::region_reporter::BackdropBlur,
    shell_theme::shell_layer_appearance::{LayerAppearance, LookComparison},
};

use super::{AppearancePreset, ShellAppearance};
use crate::panel_menus::settings_menu::panel_settings_group::PanelGroupFraming;

#[test]
fn every_preset_blurs_and_shadows_the_sidebar() {
    let plain_sidebar = ShellAppearance {
        sidebar: LayerAppearance {
            frame: FrameStyle {
                shadow_casting: ShadowCasting::Omitted,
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
            applied.sidebar.frame.shadow_casting,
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
fn floating_glass_floats_blurred_outlined_disconnected_groups() {
    let applied = AppearancePreset::FloatingGlass.applied_to(ShellAppearance::default());
    assert_eq!(
        applied.panel_layout.group_framing,
        PanelGroupFraming::Disconnected
    );
    assert!(applied.panel_layout.float_offset_px > 0.0);
    assert_eq!(applied.panels.backdrop_blur, BackdropBlur::Blurred);
    assert_eq!(applied.panels.frame.outline_tracing, OutlineTracing::Drawn);
    assert!(
        (applied.panels.frame.opacity - applied.notifications.frame.opacity).abs() < f32::EPSILON
    );
}

#[test]
fn every_preset_sets_the_whole_look_whatever_came_before() {
    let floating = AppearancePreset::FloatingGlass.applied_to(ShellAppearance::default());
    let office = AppearancePreset::BrightOffice.applied_to(ShellAppearance::default());
    AppearancePreset::ALL.into_iter().for_each(|preset| {
        assert_eq!(
            preset.applied_to(floating),
            preset.applied_to(office),
            "{preset:?}"
        );
    });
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

#[test]
fn floating_glass_alone_hides_the_screen_edge_shadow() {
    AppearancePreset::ALL.into_iter().for_each(|preset| {
        let expected = match preset {
            AppearancePreset::FloatingGlass => EdgeShadowVisibility::Hidden,
            AppearancePreset::ClearDark
            | AppearancePreset::BrightOffice
            | AppearancePreset::FrostedDark => EdgeShadowVisibility::Shown,
        };
        assert_eq!(
            preset
                .applied_to(ShellAppearance::default())
                .screen_edge_shadow
                .visibility,
            expected,
            "{preset:?}"
        );
    });
}
