use iced::{Subscription, Task};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, KeyedChildEvent, Liveness, MenuNode, NodeAction, NodeStateMessage, change_groups,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, menu_handles::menu_group_keys::DisplayGroupKey,
};
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::SystemBus;
use sottomano_toml_config::Config;

use super::{
    DisplayInput, DisplayMenu,
    color_temperature_group::ColorTemperatureMessage,
    dark_mode_group::{DarkModeMessage, dark_mode_control::DarkModeControl},
    monitor_group::MonitorMessage,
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

impl DisplayMenu {
    pub fn load() -> Task<DisplayMenuMessage> {
        DarkModeControl::load().map(DisplayMenuMessage::DarkMode)
    }

    pub fn bus_subscription(system_bus: &SystemBus) -> Subscription<DisplayMenuMessage> {
        DarkModeControl::resume_subscription(system_bus).map(DisplayMenuMessage::DarkMode)
    }

    fn close_hidden_sliders(&mut self) {
        if self[DisplayGroupKey::DarkMode].menu_reading_liveness() != Liveness::Open {
            self.dark_mode.close_sliders();
        }
    }
}

impl MenuNode for DisplayMenu {
    type Zone = TopEndZone;

    fn child_input<'node>(
        &'node self,
        parent_state: TopEndParentState<'node>,
        _config: &'node Config,
    ) -> Self::ChildInput<'node> {
        self.input(parent_state.outputs)
    }

    fn update(
        &mut self,
        message: DisplayMenuMessage,
        parent_state: TopEndParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<DisplayMenuMessage> {
        let outputs = parent_state.outputs;

        let key = match &message {
            DisplayMenuMessage::Monitor(_) => DisplayGroupKey::Monitor,
            DisplayMenuMessage::ColorTemperature(_) => DisplayGroupKey::ColorTemperature,
            DisplayMenuMessage::Wallpaper(_) => DisplayGroupKey::Wallpaper,
            DisplayMenuMessage::DarkMode(
                DarkModeMessage::State(_)
                | DarkModeMessage::Indicator(KeyedChildEvent {
                    event: ChildEvent::State(_),
                    ..
                }),
            ) => DisplayGroupKey::DarkMode,
            DisplayMenuMessage::DarkMode(message) => {
                return self
                    .dark_mode
                    .update(message.clone(), clock)
                    .map(DisplayMenuMessage::DarkMode);
            }
            DisplayMenuMessage::Shared(shared) => {
                let input = DisplayInput {
                    dark_mode: &self.dark_mode.readings,
                    outputs,
                };
                let changed = change_groups(&mut self.groups, |key, group| {
                    group.state_changed(key, shared.clone(), input, config, clock)
                });
                self.close_hidden_sliders();
                let settled = self
                    .dark_mode
                    .settled(clock)
                    .map(DisplayMenuMessage::DarkMode);
                return NodeAction::Batch(vec![changed, settled]);
            }
        };
        let closes_sliders = matches!(
            message,
            DisplayMenuMessage::DarkMode(DarkModeMessage::State(_))
        );
        let input = DisplayInput {
            dark_mode: &self.dark_mode.readings,
            outputs,
        };
        let updated = match self.groups.get_mut(&key) {
            Some(group) => group.update(key, message, input, config, clock),
            None => NodeAction::None,
        };
        if closes_sliders {
            self.close_hidden_sliders();
        }
        updated
    }

    fn subscription<'node>(
        &'node self,
        parent_state: TopEndParentState<'node>,
        config: &'node Config,
    ) -> Subscription<DisplayMenuMessage> {
        let outputs = parent_state.outputs;

        Subscription::batch([
            DarkModeControl::subscription().map(DisplayMenuMessage::DarkMode),
            self.group_subscriptions(self.input(outputs), config),
        ])
    }
}
