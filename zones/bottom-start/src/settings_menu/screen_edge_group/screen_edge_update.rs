use iced::Task;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{ChildEvent, KeyedChildEvent, NodeAction, NodeOpening},
        slider_control::{Action as SliderAction, ControlMessage},
    },
    setting_indicators::{SettingMessage, controlled_setting},
};
use sottomano_shell_themes::{theme_overrides::ThemeSetting, theme_store};
use sottomano_surfaces::{
    background_runtime::background_work::logged_failure_task,
    indicator_keys::screen_edge_indicators::{EdgeLayerSetting, ScreenEdgeIndicatorKey},
};
use sottomano_toml_config::screen_edges::Position;

use super::{PERCENT_PER_UNIT, ScreenEdgeGroup, ScreenEdgeMessage, sqlite_edge_layers};

impl ScreenEdgeGroup {
    fn persisted_overrides(&mut self) -> NodeAction<ScreenEdgeMessage> {
        self.shadow_controls.resample_sliders();
        NodeAction::Run(logged_failure_task(
            "screen edge shadow overrides: save".to_owned(),
            theme_store::save_edge_shadow_overrides(self.shadow_controls.overrides),
        ))
    }

    fn persisted_slider(
        &self,
        key: ScreenEdgeIndicatorKey,
        value: f32,
    ) -> NodeAction<ScreenEdgeMessage> {
        NodeAction::Run(
            Task::future(theme_store::save_edge_shadow_overrides(
                self.shadow_controls.overrides,
            ))
            .map(move |store_outcome| {
                ScreenEdgeMessage::Indicator(controlled_setting(
                    key,
                    ControlMessage::persisted(value, store_outcome),
                ))
            }),
        )
    }

    fn change_visibility(&mut self, message: &SettingMessage) -> NodeAction<ScreenEdgeMessage> {
        self.shadow_controls.overrides.visibility = match message {
            SettingMessage::Pressed => {
                ThemeSetting::Overridden(self.shadow_controls.visibility().toggled())
            }
            SettingMessage::ResetToTheme => ThemeSetting::FromTheme,
            SettingMessage::Controlled(_) => return NodeAction::None,
        };
        self.persisted_overrides()
    }

    fn change_opacity(&mut self, message: SettingMessage) -> NodeAction<ScreenEdgeMessage> {
        let shadow_controls = &mut self.shadow_controls;
        match message {
            SettingMessage::Pressed => NodeAction::None,
            SettingMessage::ResetToTheme => {
                shadow_controls.overrides.opacity = ThemeSetting::FromTheme;
                self.persisted_overrides()
            }
            SettingMessage::Controlled(control) => {
                let SliderAction::Commit(opacity_percent) = shadow_controls.opacity.update(control)
                else {
                    return NodeAction::None;
                };
                shadow_controls.overrides.opacity =
                    ThemeSetting::Overridden(opacity_percent / PERCENT_PER_UNIT);
                self.persisted_slider(ScreenEdgeIndicatorKey::EdgeShadowOpacity, opacity_percent)
            }
        }
    }

    fn change_reach(&mut self, message: SettingMessage) -> NodeAction<ScreenEdgeMessage> {
        let shadow_controls = &mut self.shadow_controls;
        match message {
            SettingMessage::Pressed => NodeAction::None,
            SettingMessage::ResetToTheme => {
                shadow_controls.overrides.reach_px = ThemeSetting::FromTheme;
                self.persisted_overrides()
            }
            SettingMessage::Controlled(control) => {
                let SliderAction::Commit(reach_px) = shadow_controls.reach_px.update(control)
                else {
                    return NodeAction::None;
                };
                shadow_controls.overrides.reach_px = ThemeSetting::Overridden(reach_px);
                self.persisted_slider(ScreenEdgeIndicatorKey::EdgeShadowReach, reach_px)
            }
        }
    }

    fn change_edge_layer(
        &mut self,
        edge: Position,
        setting: EdgeLayerSetting,
        message: &SettingMessage,
    ) -> NodeAction<ScreenEdgeMessage> {
        match message {
            SettingMessage::Pressed => {
                let behaviour = self.edge_layers.edge_mut(edge);
                match setting {
                    EdgeLayerSetting::RestingForm(resting_form) => {
                        behaviour.resting_form = resting_form;
                    }
                    EdgeLayerSetting::WindowOverlap => {
                        behaviour.window_overlap = behaviour.window_overlap.toggled();
                    }
                }
                NodeAction::Run(logged_failure_task(
                    "edge layer behaviour: save".to_owned(),
                    sqlite_edge_layers::save(edge, *behaviour),
                ))
            }
            SettingMessage::ResetToTheme | SettingMessage::Controlled(_) => NodeAction::None,
        }
    }

    pub fn update(&mut self, message: ScreenEdgeMessage) -> NodeAction<ScreenEdgeMessage> {
        match message {
            ScreenEdgeMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(message) => match key {
                    ScreenEdgeIndicatorKey::EdgeShadow => self.change_visibility(&message),
                    ScreenEdgeIndicatorKey::EdgeShadowOpacity => self.change_opacity(message),
                    ScreenEdgeIndicatorKey::EdgeShadowReach => self.change_reach(message),
                    ScreenEdgeIndicatorKey::EdgeLayer { edge, setting } => {
                        self.change_edge_layer(edge, setting, &message)
                    }
                },
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            ScreenEdgeMessage::ThemeShadowChanged {
                theme,
                theme_shadow,
            } => {
                self.shadow_controls.theme = theme;
                self.shadow_controls.theme_shadow = theme_shadow;
                self.shadow_controls.resample_sliders();
                NodeAction::None
            }
            ScreenEdgeMessage::EdgeLayersLoaded(edge_layers) => {
                self.edge_layers = edge_layers;
                NodeAction::None
            }
            ScreenEdgeMessage::OverridesAdopted(overrides) => {
                self.shadow_controls.overrides = overrides;
                self.shadow_controls.resample_sliders();
                NodeAction::None
            }
            ScreenEdgeMessage::State(message) => {
                let changed = self.indicators.state_changed(message, &mut self.state);
                if self.state.opening() == NodeOpening::Closed {
                    self.shadow_controls.opacity.close();
                    self.shadow_controls.reach_px.close();
                }
                changed
            }
        }
    }
}
