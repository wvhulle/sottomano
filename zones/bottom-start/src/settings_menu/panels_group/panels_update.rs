use iced::Task;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{ChildEvent, KeyedChildEvent, NodeAction, NodeOpening},
        slider_control::{Action as SliderAction, ControlMessage},
    },
    menu_update::ShellRequest,
    setting_indicators::{SettingMessage, controlled_setting},
};
use sottomano_shell_themes::{theme_overrides::ThemeSetting, theme_store};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, sqlite_singleton_flag},
    indicator_keys::panels_indicators::PanelsIndicatorKey,
};

use super::{PanelsGroup, PanelsMessage};

impl PanelsGroup {
    fn saved_framing_overrides(&self) -> Task<PanelsMessage> {
        logged_failure_task(
            "panel framing overrides: save".to_owned(),
            theme_store::save_panel_framing_overrides(self.framing_controls.framing_overrides),
        )
    }

    fn reflowed(task: Task<PanelsMessage>) -> NodeAction<PanelsMessage> {
        NodeAction::Batch(vec![
            NodeAction::Run(task),
            NodeAction::Shell(ShellRequest::ReservePanelSpace),
        ])
    }

    fn change_float_offset(&mut self, message: SettingMessage) -> NodeAction<PanelsMessage> {
        let framing_before = self.framing();
        let framing_controls = &mut self.framing_controls;
        let control = match message {
            SettingMessage::Pressed => return NodeAction::None,
            SettingMessage::ResetToTheme => {
                framing_controls.framing_overrides.float_offset_px = ThemeSetting::FromTheme;
                framing_controls.resample_float_offset();
                return Self::reflowed(self.saved_framing_overrides());
            }
            SettingMessage::Controlled(control) => control,
        };
        let persisting = match framing_controls.float_offset.update(control) {
            SliderAction::Commit(value) => {
                framing_controls.framing_overrides.float_offset_px =
                    ThemeSetting::Overridden(value);
                Task::future(theme_store::save_panel_framing_overrides(
                    framing_controls.framing_overrides,
                ))
                .map(move |store_outcome| {
                    PanelsMessage::Indicator(controlled_setting(
                        PanelsIndicatorKey::FloatOffset,
                        ControlMessage::persisted(value, store_outcome),
                    ))
                })
            }
            SliderAction::None
            | SliderAction::Opened
            | SliderAction::Adjust(_)
            | SliderAction::Right => Task::none(),
        };
        if self.framing() == framing_before {
            NodeAction::Run(persisting)
        } else {
            Self::reflowed(persisting)
        }
    }

    fn change_group_framing(&mut self, message: &SettingMessage) -> NodeAction<PanelsMessage> {
        self.framing_controls.framing_overrides.group_framing = match message {
            SettingMessage::Pressed => ThemeSetting::Overridden(self.group_framing().toggled()),
            SettingMessage::ResetToTheme => ThemeSetting::FromTheme,
            SettingMessage::Controlled(_) => return NodeAction::None,
        };
        NodeAction::Run(self.saved_framing_overrides())
    }

    fn change_group_collapsing(&mut self, message: &SettingMessage) -> NodeAction<PanelsMessage> {
        match message {
            SettingMessage::Pressed => {
                let framing_controls = &mut self.framing_controls;
                framing_controls.group_collapsing = framing_controls.group_collapsing.toggled();
                NodeAction::Run(logged_failure_task(
                    "panel group collapsing: save".to_owned(),
                    sqlite_singleton_flag::save(framing_controls.group_collapsing),
                ))
            }
            SettingMessage::ResetToTheme | SettingMessage::Controlled(_) => NodeAction::None,
        }
    }

    pub fn update(&mut self, message: PanelsMessage) -> NodeAction<PanelsMessage> {
        match message {
            PanelsMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(message) => match key {
                    PanelsIndicatorKey::Layer(layer_key) => self
                        .layer
                        .update(layer_key, message)
                        .map(PanelsMessage::Indicator),
                    PanelsIndicatorKey::FloatOffset => self.change_float_offset(message),
                    PanelsIndicatorKey::DisconnectedGroups => self.change_group_framing(&message),
                    PanelsIndicatorKey::StayExpanded => self.change_group_collapsing(&message),
                },
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            PanelsMessage::Appearance(message) => {
                self.layer.adopt(message);
                NodeAction::None
            }
            PanelsMessage::CollapsingLoaded(group_collapsing) => {
                self.framing_controls.group_collapsing = group_collapsing;
                NodeAction::None
            }
            PanelsMessage::ThemeFramingChanged {
                theme_framing,
                theme_contrast,
            } => {
                self.framing_controls.theme_framing = theme_framing;
                self.theme_contrast = theme_contrast;
                self.framing_controls.resample_float_offset();
                NodeAction::Shell(ShellRequest::ReservePanelSpace)
            }
            PanelsMessage::FramingOverridesAdopted(framing_overrides) => {
                self.framing_controls.framing_overrides = framing_overrides;
                self.framing_controls.resample_float_offset();
                NodeAction::Shell(ShellRequest::ReservePanelSpace)
            }
            PanelsMessage::State(message) => {
                let changed = self.indicators.state_changed(message, &mut self.state);
                if self.state.opening() == NodeOpening::Closed {
                    self.framing_controls.float_offset.close();
                    self.layer.close();
                }
                changed
            }
        }
    }
}
