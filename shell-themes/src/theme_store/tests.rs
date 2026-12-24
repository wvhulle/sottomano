use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

use super::*;
use crate::shell_themes::SHELL_THEMES;

#[test]
fn fresh_store_holds_the_default_theme_without_overrides() {
    let mut connection = migrated_in_memory_store();
    assert_eq!(
        read_stored_theme(&mut connection).unwrap(),
        StoredTheme::default()
    );
}

#[test]
fn overrides_survive_a_reload_and_selecting_a_theme_clears_them() {
    let mut connection = migrated_in_memory_store();
    write_selected_theme(&mut connection, ShellTheme::Frosted).unwrap();
    let sidebar = LayerOverrides {
        opacity: ThemeSetting::Overridden(0.5),
        backdrop_blur: ThemeSetting::Overridden(BackdropBlur::Clear),
        outline_tracing: ThemeSetting::Overridden(OutlineTracing::Omitted),
        ..LayerOverrides::default()
    };
    let panel_framing = PanelFramingOverrides {
        group_framing: ThemeSetting::Overridden(PanelGroupFraming::Disconnected),
        float_offset_px: ThemeSetting::Overridden(6.0),
    };
    let screen_edge_shadow = EdgeShadowOverrides {
        visibility: ThemeSetting::Overridden(EdgeShadowVisibility::Hidden),
        ..EdgeShadowOverrides::default()
    };
    write_layer_overrides(&mut connection, ShellLayer::Sidebar, sidebar).unwrap();
    write_panel_framing_overrides(&mut connection, panel_framing).unwrap();
    write_edge_shadow_overrides(&mut connection, screen_edge_shadow).unwrap();
    assert_eq!(
        read_stored_theme(&mut connection).unwrap(),
        StoredTheme {
            theme: ShellTheme::Frosted,
            overrides: ShellOverrides {
                panel_framing,
                sidebar,
                screen_edge_shadow,
                ..ShellOverrides::default()
            },
        }
    );
    write_layer_overrides(
        &mut connection,
        ShellLayer::Sidebar,
        LayerOverrides {
            opacity: ThemeSetting::FromTheme,
            ..sidebar
        },
    )
    .unwrap();
    assert_eq!(
        read_stored_theme(&mut connection)
            .unwrap()
            .overrides
            .sidebar
            .opacity,
        ThemeSetting::FromTheme
    );
    write_selected_theme(&mut connection, ShellTheme::Office).unwrap();
    assert_eq!(
        read_stored_theme(&mut connection).unwrap(),
        StoredTheme {
            theme: ShellTheme::Office,
            overrides: ShellOverrides::default(),
        }
    );
}

#[test]
fn switch_names_round_trip_and_unknown_names_fail() {
    assert_eq!(
        named_backdrop_blur(backdrop_blur_name(BackdropBlur::Blurred).to_owned()).unwrap(),
        BackdropBlur::Blurred
    );
    assert_eq!(
        named_shadow_casting(shadow_casting_name(ShadowCasting::Omitted).to_owned()).unwrap(),
        ShadowCasting::Omitted
    );
    assert_eq!(
        named_outline_tracing(outline_tracing_name(OutlineTracing::Drawn).to_owned()).unwrap(),
        OutlineTracing::Drawn
    );
    assert_eq!(
        named_group_framing(group_framing_name(PanelGroupFraming::Disconnected).to_owned())
            .unwrap(),
        PanelGroupFraming::Disconnected
    );
    assert_eq!(
        named_edge_shadow_visibility(
            edge_shadow_visibility_name(EdgeShadowVisibility::Hidden).to_owned()
        )
        .unwrap(),
        EdgeShadowVisibility::Hidden
    );
    named_backdrop_blur("frosted".to_owned()).unwrap_err();
    ShellTheme::try_from("neon".to_owned()).unwrap_err();
    ShellLayer::try_from("dock".to_owned()).unwrap_err();
}

#[test]
fn theme_and_layer_names_round_trip() {
    SHELL_THEMES.into_iter().for_each(|theme| {
        assert_eq!(
            ShellTheme::try_from(theme.stored_name().to_owned()).unwrap(),
            theme
        );
    });
    [
        ShellLayer::Panels,
        ShellLayer::Sidebar,
        ShellLayer::Notifications,
        ShellLayer::Tooltips,
        ShellLayer::Menus,
    ]
    .into_iter()
    .for_each(|layer| {
        assert_eq!(
            ShellLayer::try_from(layer.stored_name().to_owned()).unwrap(),
            layer
        );
    });
}
