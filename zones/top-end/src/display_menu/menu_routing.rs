use sottomano_panel_nodes::group_indicators::node_tree::{
    MenuNode, NodeAction, NodeStateMessage, share_state_change,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, menu_handles::menu_group_keys::DisplayGroupKey,
};
use sottomano_toml_config::Config;

use super::{
    DisplayInput, DisplayMenu, color_temperature_group::ColorTemperatureMessage,
    dark_mode_group::DarkModeMessage, monitor_group::MonitorMessage,
    unsplash_wallpaper_group::WallpaperMessage,
};
use crate::{TopEndParentState, TopEndZone};

#[derive(Debug, Clone)]
pub enum DisplayMenuMessage {
    Monitor(MonitorMessage),
    DarkMode(DarkModeMessage),
    ColorTemperature(ColorTemperatureMessage),
    Wallpaper(WallpaperMessage),
    Shared(NodeStateMessage),
}

impl MenuNode for DisplayMenu {
    type Zone = TopEndZone;

    fn child_input<'node>(
        &'node self,
        parent_state: TopEndParentState<'node>,
        _config: &'node Config,
    ) -> Self::ChildInput<'node> {
        DisplayInput::from(parent_state)
    }

    fn update(
        &mut self,
        message: DisplayMenuMessage,
        parent_state: TopEndParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<DisplayMenuMessage> {
        let input = DisplayInput::from(parent_state);
        let key = match &message {
            DisplayMenuMessage::Monitor(_) => DisplayGroupKey::Monitor,
            DisplayMenuMessage::ColorTemperature(_) => DisplayGroupKey::ColorTemperature,
            DisplayMenuMessage::Wallpaper(_) => DisplayGroupKey::Wallpaper,
            DisplayMenuMessage::DarkMode(_) => DisplayGroupKey::DarkMode,
            DisplayMenuMessage::Shared(shared) => {
                return share_state_change(&mut self.groups, shared, input, config, clock);
            }
        };
        match self.groups.get_mut(&key) {
            Some(group) => group.update(key, message, input, config, clock),
            None => NodeAction::None,
        }
    }
}

impl<'parent> From<TopEndParentState<'parent>> for DisplayInput<'parent> {
    fn from(parent_state: TopEndParentState<'parent>) -> Self {
        Self {
            dark_mode: parent_state.dark_mode,
            outputs: parent_state.outputs,
        }
    }
}
