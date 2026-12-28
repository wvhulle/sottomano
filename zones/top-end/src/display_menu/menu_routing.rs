use std::collections::HashMap;

use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription, Task,
    widget::{Column, Row, Space},
};
use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, ChildEvent, DrawPlacement, KeyedChildEvent, Liveness, NodeAction,
    NodeStateMessage, PanelNode, change_groups, panel_node::PanelNode as IndexedNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    menu_handles::{menu_group_keys::DisplayGroupKey, node_key::NodeKey},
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

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        outputs: &'node HashMap<String, OutputInfo>,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, DisplayMenuMessage>> {
        self.group_cascades(self.input(outputs), config, clock, layout, open_submenus)
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        outputs: &HashMap<String, OutputInfo>,
    ) -> Option<HoverCard> {
        match self.group_card(key, self.input(outputs), config, clock) {
            CardOffer::Card(hover_card) => Some(hover_card),
            CardOffer::NoCard => None,
        }
    }

    fn close_hidden_sliders(&mut self) {
        if self[DisplayGroupKey::DarkMode].menu_reading_liveness() != Liveness::Open {
            self.dark_mode.close_sliders();
        }
    }
}

impl PanelNode for DisplayMenu {
    type Message = DisplayMenuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent HashMap<String, OutputInfo>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        (): (),
        outputs: &'node HashMap<String, OutputInfo>,
    ) -> Element<'node, DisplayMenuMessage> {
        let input = self.input(outputs);
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(self.group_views(
                    input,
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                ))
                .into()
            }
            DrawPlacement::PanelItem => {
                Row::with_children(self.group_views(input, config, clock, placement))
                    .align_y(Alignment::Center)
                    .into()
            }
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: DisplayMenuMessage,
        config: &Config,
        clock: Clock,
        outputs: &HashMap<String, OutputInfo>,
    ) -> NodeAction<DisplayMenuMessage> {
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

    fn subscription(
        &self,
        config: &Config,
        outputs: &HashMap<String, OutputInfo>,
    ) -> Subscription<DisplayMenuMessage> {
        Subscription::batch([
            DarkModeControl::subscription().map(DisplayMenuMessage::DarkMode),
            self.group_subscriptions(self.input(outputs), config),
        ])
    }
}
