use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{ChildEvent, KeyedChildEvent, NodeAction, NodeOpening},
        slider_control::Action as SliderAction,
    },
    setting_indicators::SettingMessage,
};
use sottomano_surfaces::{
    background_runtime::background_work::logged_failure_task,
    indicator_keys::window_styling_indicators::WindowStylingIndicatorKey,
};

use super::{WindowsGroup, WindowsMessage, sqlite_compositor_styling};

impl WindowsGroup {
    fn toggle(&mut self, key: WindowStylingIndicatorKey) -> NodeAction<WindowsMessage> {
        let styling_controls = &mut self.styling_controls;
        match key {
            WindowStylingIndicatorKey::Xray => {
                styling_controls.blur_depth = styling_controls.blur_depth.toggled();
                let blur_saved = logged_failure_task(
                    "shell blur depth: save".to_owned(),
                    sqlite_compositor_styling::save_blur_depth(styling_controls.blur_depth),
                );
                NodeAction::Batch(vec![NodeAction::Run(blur_saved), self.save_rules()])
            }
            WindowStylingIndicatorKey::SwitchHeat => {
                NodeAction::Run(styling_controls.switch_heat.flip())
            }
            WindowStylingIndicatorKey::CornerRadius | WindowStylingIndicatorKey::Gaps => {
                NodeAction::None
            }
        }
    }

    fn change_setting(
        &mut self,
        key: WindowStylingIndicatorKey,
        message: SettingMessage,
    ) -> NodeAction<WindowsMessage> {
        let control = match message {
            SettingMessage::Pressed => return self.toggle(key),
            SettingMessage::ResetToTheme => return NodeAction::None,
            SettingMessage::Controlled(control) => control,
        };
        let slider = match key {
            WindowStylingIndicatorKey::CornerRadius => &mut self.styling_controls.corner_radius,
            WindowStylingIndicatorKey::Gaps => &mut self.styling_controls.gaps,
            WindowStylingIndicatorKey::Xray | WindowStylingIndicatorKey::SwitchHeat => {
                return NodeAction::None;
            }
        };
        let SliderAction::Commit(value) = slider.update(control) else {
            return NodeAction::None;
        };
        self.persist_committed_slider(key, value)
    }

    pub fn update(&mut self, message: WindowsMessage) -> NodeAction<WindowsMessage> {
        match message {
            WindowsMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(message) => self.change_setting(key, message),
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            WindowsMessage::SwitchHeatLoaded(heat_visibility) => {
                self.styling_controls
                    .switch_heat
                    .adopt_loaded(heat_visibility);
                NodeAction::None
            }
            WindowsMessage::WindowTaggingProbed(window_tagging) => {
                self.styling_controls.window_tagging = window_tagging;
                NodeAction::None
            }
            WindowsMessage::ModifierBindSupportProbed(modifier_bind_support) => {
                self.adopt_modifier_bind_support(modifier_bind_support)
            }
            WindowsMessage::StylingLoaded(styling) => self.adopt_loaded_styling(styling),
            WindowsMessage::RulesRendered(rendered) => self.adopt_rendered_rules(rendered),
            WindowsMessage::RulesWritten(written) => self.finish_rules_write(written),
            WindowsMessage::State(message) => {
                let changed = self.indicators.state_changed(message, &mut self.state);
                if self.state.opening() == NodeOpening::Closed {
                    self.styling_controls.corner_radius.close();
                    self.styling_controls.gaps.close();
                }
                changed
            }
        }
    }
}
