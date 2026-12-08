use std::{collections::HashMap, iter};

use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription, Task,
    widget::{Column, Space, row},
};
use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::hover_card_source_delivery::HoverCard},
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::DesktopBuses;
use sottomano_toml_config::Config;

use super::{
    DisplayMenu,
    color_temperature_group::ColorTemperatureMessage,
    dark_mode_group::{DarkModeGroup, DarkModeMessage},
    monitor_group::MonitorMessage,
    wallpaper_group::WallpaperMessage,
};

#[derive(Clone, Copy)]
pub struct DisplayMenuFromParent<'parent> {
    pub outputs: &'parent HashMap<String, OutputInfo>,
}

#[derive(Debug, Clone)]
pub enum DisplayMenuMessage {
    Monitor(MonitorMessage),
    DarkMode(DarkModeMessage),
    ColorTemperature(ColorTemperatureMessage),
    Wallpaper(WallpaperMessage),
    Shared(NodeStateMessage),
}

impl DisplayMenu {
    pub fn load(&self) -> Task<DisplayMenuMessage> {
        DarkModeGroup::load().map(DisplayMenuMessage::DarkMode)
    }

    pub fn bus_subscription(&self, buses: &DesktopBuses) -> Subscription<DisplayMenuMessage> {
        DarkModeGroup::resume_subscription(buses).map(DisplayMenuMessage::DarkMode)
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        outputs: &HashMap<String, OutputInfo>,
    ) -> Option<HoverCard> {
        let row = NodeName::Named(key.name.clone());
        match key.group.family {
            IndicatorGroupFamily::Monitor => self.monitor_group.card(&row, config, clock, outputs),
            IndicatorGroupFamily::DarkMode => self.dark_mode_group.card(config, clock, &row),
            IndicatorGroupFamily::ColorTemperature => {
                self.color_temperature_group.card(config, clock, &row)
            }
            IndicatorGroupFamily::Wallpaper => self.wallpaper_group.card(config, clock, &row),
            _ => None,
        }
    }
}

impl PanelNode for DisplayMenu {
    type Message = DisplayMenuMessage;
    type FromParent<'parent> = DisplayMenuFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, DisplayMenuMessage> {
        let groups_at = |place| {
            [
                self.monitor_group
                    .view(config, clock, place, from_parent.outputs, ())
                    .map(DisplayMenuMessage::Monitor),
                self.dark_mode_group
                    .view(config, clock, place, (), ())
                    .map(DisplayMenuMessage::DarkMode),
                self.color_temperature_group
                    .view(config, clock, place, (), ())
                    .map(DisplayMenuMessage::ColorTemperature),
                self.wallpaper_group
                    .view(config, clock, place, (), ())
                    .map(DisplayMenuMessage::Wallpaper),
            ]
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => {
                Column::with_children(groups_at(DrawPlacement::MenuHeader(layout))).into()
            }
            DrawPlacement::PanelItem => row(groups_at(DrawPlacement::PanelItem))
                .align_y(Alignment::Center)
                .into(),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: DisplayMenuMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<DisplayMenuMessage> {
        match message {
            DisplayMenuMessage::Monitor(message) => self
                .monitor_group
                .update(message, config, clock, ())
                .map(DisplayMenuMessage::Monitor),
            DisplayMenuMessage::DarkMode(message) => self
                .dark_mode_group
                .update(message, config, clock, ())
                .map(DisplayMenuMessage::DarkMode),
            DisplayMenuMessage::ColorTemperature(message) => self
                .color_temperature_group
                .update(message, config, clock, ())
                .map(DisplayMenuMessage::ColorTemperature),
            DisplayMenuMessage::Wallpaper(message) => self
                .wallpaper_group
                .update(message, config, clock, ())
                .map(DisplayMenuMessage::Wallpaper),
            DisplayMenuMessage::Shared(shared) => {
                let restore = shared;
                NodeAction::Batch(vec![
                    self.monitor_group
                        .update(MonitorMessage::State(restore.clone()), config, clock, ())
                        .map(DisplayMenuMessage::Monitor),
                    self.dark_mode_group
                        .update(DarkModeMessage::State(restore.clone()), config, clock, ())
                        .map(DisplayMenuMessage::DarkMode),
                    self.color_temperature_group
                        .update(
                            ColorTemperatureMessage::State(restore.clone()),
                            config,
                            clock,
                            (),
                        )
                        .map(DisplayMenuMessage::ColorTemperature),
                    self.wallpaper_group
                        .update(WallpaperMessage::State(restore), config, clock, ())
                        .map(DisplayMenuMessage::Wallpaper),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<DisplayMenuMessage> {
        Subscription::batch([
            self.monitor_group
                .subscription(config, ())
                .map(DisplayMenuMessage::Monitor),
            self.dark_mode_group
                .subscription(config, ())
                .map(DisplayMenuMessage::DarkMode),
            self.color_temperature_group
                .subscription(config, ())
                .map(DisplayMenuMessage::ColorTemperature),
            self.wallpaper_group
                .subscription(config, ())
                .map(DisplayMenuMessage::Wallpaper),
        ])
    }
}

impl DisplayMenu {
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        outputs: &'node HashMap<String, OutputInfo>,
        layout: MenuRowLayout,
    ) -> Vec<CascadeGroup<'node, DisplayMenuMessage>> {
        iter::once(
            CascadeGroup {
                identity: self.monitor_group.state.identity.clone(),
                header: self.monitor_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    outputs,
                    (),
                ),
                rows: self.monitor_group.rows_view(config, clock, outputs, layout),
            }
            .map(DisplayMenuMessage::Monitor),
        )
        .chain(iter::once(
            CascadeGroup {
                identity: self.dark_mode_group.state.identity.clone(),
                header: self.dark_mode_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.dark_mode_group.rows_view(config, clock, layout),
            }
            .map(DisplayMenuMessage::DarkMode),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.color_temperature_group.state.identity.clone(),
                header: self.color_temperature_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self
                    .color_temperature_group
                    .rows_view(config, clock, layout),
            }
            .map(DisplayMenuMessage::ColorTemperature),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.wallpaper_group.state.identity.clone(),
                header: self.wallpaper_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.wallpaper_group.rows_view(config, clock, layout),
            }
            .map(DisplayMenuMessage::Wallpaper),
        ))
        .collect()
    }
}
