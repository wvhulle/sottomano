use sottomano_panel_nodes::{
    group_indicators::toggle_control::{SwitchPosition, SwitchPresses},
    setting_indicators::setting_switch::{SettingSwitch, SwitchReading},
};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_keys::screen_edge_indicators::{EdgeLayerSetting, ScreenEdgeIndicatorKey},
};
use sottomano_toml_config::screen_edges::Position;

use super::{ScreenEdgeGroup, ScreenEdgeInput};

fn overlap_reading(input: ScreenEdgeInput<'_>, edge: Position) -> SwitchReading {
    SwitchReading::from(SwitchPosition::from(
        input.edge_layers.edge(edge).window_overlap,
    ))
}

pub fn window_overlap_switch(edge: Position) -> SettingSwitch<ScreenEdgeGroup> {
    let title = ScreenEdgeIndicatorKey::EdgeLayer {
        edge,
        setting: EdgeLayerSetting::WindowOverlap,
    }
    .title();
    let presses = SwitchPresses {
        turning_on: "keep windows out of the space this layer takes at rest",
        turning_off: "let windows extend underneath this layer",
    };
    let vertical: fn(SwitchPosition) -> Phosphor =
        |_position| Phosphor::ArrowsInLineVertical(Weight::Regular);
    match edge {
        Position::Top => SettingSwitch::new(title, vertical, presses, |input| {
            overlap_reading(input, Position::Top)
        }),
        Position::Bottom => SettingSwitch::new(title, vertical, presses, |input| {
            overlap_reading(input, Position::Bottom)
        }),
        Position::Left => SettingSwitch::new(
            title,
            |_position| Phosphor::ArrowsInLineHorizontal(Weight::Regular),
            presses,
            |input| overlap_reading(input, Position::Left),
        ),
    }
}
