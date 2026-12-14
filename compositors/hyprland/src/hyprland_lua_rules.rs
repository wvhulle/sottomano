use std::path::Path;

use sottomano_compositor_model::compositor_styling_model::{
    CompositorStyling, HeatLevelBorder, MENU_HINTS_SHOW, ShellBlurDepth, StyledSurface, SwitchHeat,
};

use crate::hyprland_lua_syntax::{LuaCall, LuaField, LuaValue};

fn hyprland_color(palette_color: &str) -> String {
    let hex_digits = palette_color.trim_start_matches('#');
    match hex_digits.len() {
        6 => format!("rgb({hex_digits})"),
        _ => format!("rgba({hex_digits})"),
    }
}

fn general_fields(styling: CompositorStyling, switch_heat: &SwitchHeat) -> Vec<LuaField> {
    let gaps = styling.layout.gaps_px.round();
    let gap_fields = [
        LuaField::new("gaps_in", (gaps / 2.0).round() as i64),
        LuaField::new("gaps_out", gaps as i64),
    ];
    match switch_heat {
        SwitchHeat::Hidden => gap_fields.into(),
        SwitchHeat::Shown {
            focus_ring_color,
            neutral_border_color,
            ..
        } => gap_fields
            .into_iter()
            .chain([LuaField::new(
                "col",
                vec![
                    LuaField::new("active_border", hyprland_color(focus_ring_color)),
                    LuaField::new("inactive_border", hyprland_color(neutral_border_color)),
                ],
            )])
            .collect(),
    }
}

fn config_call(styling: CompositorStyling, switch_heat: &SwitchHeat) -> LuaCall {
    LuaCall::new(
        ["hl", "config"],
        [LuaValue::from(vec![
            LuaField::new("general", general_fields(styling, switch_heat)),
            LuaField::new(
                "decoration",
                vec![LuaField::new(
                    "rounding",
                    styling.layout.window_corner_radius_px.round() as i64,
                )],
            ),
        ])],
    )
}

fn layer_rule_call(surface: StyledSurface, styling: CompositorStyling) -> Option<LuaCall> {
    let (StyledSurface::Panel | StyledSurface::NotificationToasts) = surface else {
        return None;
    };
    Some(LuaCall::new(
        ["hl", "layer_rule"],
        [LuaValue::from(vec![
            LuaField::new("name", surface.namespace()),
            LuaField::new(
                "match",
                vec![LuaField::new(
                    "namespace",
                    format!("^{}$", surface.namespace()),
                )],
            ),
            LuaField::new("blur", true),
            LuaField::new("xray", styling.blur_depth == ShellBlurDepth::WallpaperOnly),
        ])],
    ))
}

fn menu_hint_bind_call(control_program: &Path) -> LuaCall {
    LuaCall::new(
        ["hl", "bind"],
        [
            LuaValue::from("SUPER + CTRL + space"),
            LuaValue::from(LuaCall::new(
                ["hl", "dsp", "exec_cmd"],
                [LuaValue::from(format!(
                    "{} {}",
                    control_program.display(),
                    MENU_HINTS_SHOW.join(" ")
                ))],
            )),
        ],
    )
}

fn heat_level_rule_call(level_border: &HeatLevelBorder, focus_ring_color: &str) -> LuaCall {
    let window_tag = level_border.window_tag();
    LuaCall::new(
        ["hl", "window_rule"],
        [LuaValue::from(vec![
            LuaField::new("name", window_tag.clone()),
            LuaField::new("match", vec![LuaField::new("tag", window_tag)]),
            LuaField::new(
                "border_color",
                format!(
                    "{} {}",
                    hyprland_color(focus_ring_color),
                    hyprland_color(&level_border.border_color)
                ),
            ),
        ])],
    )
}

pub(crate) fn hyprland_rule_calls(
    styling: CompositorStyling,
    switch_heat: &SwitchHeat,
    control_program: &Path,
) -> Vec<LuaCall> {
    let heat_level_rules = match switch_heat {
        SwitchHeat::Hidden => Vec::new(),
        SwitchHeat::Shown {
            focus_ring_color,
            level_borders,
            ..
        } => level_borders
            .iter()
            .map(|level_border| heat_level_rule_call(level_border, focus_ring_color))
            .collect(),
    };
    [
        config_call(styling, switch_heat),
        menu_hint_bind_call(control_program),
    ]
    .into_iter()
    .chain(
        StyledSurface::ALL
            .into_iter()
            .filter_map(|surface| layer_rule_call(surface, styling)),
    )
    .chain(heat_level_rules)
    .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use sottomano_compositor_model::{
        compositor_backend::CompositorBackend,
        compositor_styling_model::{
            AppWindowLayout, CompositorRulesRendering, CompositorStyling, EdgeShadowLook,
            HeatLevelBorder, MenuHintTrigger, ModifierBindSupport, ShellBlurDepth, SwitchHeat,
        },
    };

    use crate::HyprlandBackend;

    fn styled() -> CompositorStyling {
        CompositorStyling {
            blur_depth: ShellBlurDepth::WallpaperOnly,
            layout: AppWindowLayout {
                window_corner_radius_px: 7.5,
                gaps_px: 10.0,
            },
        }
    }

    #[test]
    fn each_heat_level_gets_a_border_rule_matched_by_its_tag() {
        let switch_heat = SwitchHeat::Shown {
            focus_ring_color: "#95e6cb".to_owned(),
            neutral_border_color: "#0b0e14".to_owned(),
            level_borders: vec![HeatLevelBorder {
                recent_switches: 3,
                border_color: "#ffb454".to_owned(),
            }],
        };
        let rendered = HyprlandBackend
            .rendered_rules(&CompositorRulesRendering {
                styling: styled(),
                switch_heat,
                edge_shadow_look: EdgeShadowLook::default(),
                modifier_bind_support: ModifierBindSupport::ChordOnly,
                hint_trigger: MenuHintTrigger::Hold,
                control_program: PathBuf::from("/run/sottomanoctl"),
            })
            .unwrap();
        assert!(rendered.contains("active_border = \"rgb(95e6cb)\""));
        assert!(rendered.contains(
            "hl.window_rule({ name = \"sottomano-heat-3\", match = { tag = \"sottomano-heat-3\" \
             }, border_color = \"rgb(95e6cb) rgb(ffb454)\" })"
        ));
        assert!(rendered.contains(
            "hl.bind(\"SUPER + CTRL + space\", hl.dsp.exec_cmd(\"/run/sottomanoctl menus hints \
             show\"))"
        ));
    }
}
