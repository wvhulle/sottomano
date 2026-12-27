use std::io;

use iced::Task;
use sottomano_compositor_model::{
    compositor_backend::CompositorFeatureSupport,
    compositor_ids::WindowId,
    compositor_requests::CompositorRequest,
    compositor_styling_model::{
        AppWindowLayout, CompositorStyling, EdgeShadowLook, HeatLevelBorder, ModifierBindSupport,
        StylingControl, WindowHeat,
    },
    compositor_window_state::CompositorWindowState,
};
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::NodeAction,
        slider_control::{ControlMessage, ControlWriteFailure},
    },
    menu_update::ShellRequest,
    setting_indicators::controlled_setting,
};
use sottomano_surfaces::indicator_keys::window_styling_indicators::WindowStylingIndicatorKey;
use sottomano_system_commands::compositor_rule_files::{RulesSaveError, SaveStep};
use sottomano_system_readings::sqlite_state_store::StoreError;
use sottomano_toml_config::Config;

use super::{
    WindowsGroup, WindowsMessage, sqlite_compositor_styling, switch_heat_borders::SwitchHeatBorders,
};

fn report_unsaved_rules(save_error: &RulesSaveError) {
    match save_error {
        RulesSaveError::Rendering(_) => tracing::warn!(error = %save_error, "compositor rules"),
        RulesSaveError::StylingNotLoaded => {
            tracing::debug!(error = %save_error, "compositor rules");
        }
    }
}

fn written_outcome(written: Result<(), StoreError>) -> Result<(), ControlWriteFailure> {
    written.map_err(|store_error| {
        tracing::warn!(error = %store_error, "compositor styling not saved");
        ControlWriteFailure::Rejected
    })
}

fn followed_rules_save(saved: Result<SaveStep, RulesSaveError>) -> NodeAction<WindowsMessage> {
    match saved {
        Ok(SaveStep::StartWrite(rules_write)) => NodeAction::Run(Task::perform(
            rules_write.run(),
            WindowsMessage::RulesWritten,
        )),
        Ok(SaveStep::Render(rendering)) => {
            NodeAction::Shell(ShellRequest::RenderCompositorRules(rendering))
        }
        Ok(SaveStep::WriteInFlight | SaveStep::NothingInFlight) => NodeAction::None,
        Err(save_error) => {
            report_unsaved_rules(&save_error);
            NodeAction::None
        }
    }
}

impl WindowsGroup {
    pub fn load(&self) -> Task<WindowsMessage> {
        Task::batch([
            SwitchHeatBorders::load(),
            Task::perform(
                sqlite_compositor_styling::load(),
                WindowsMessage::StylingLoaded,
            ),
        ])
    }

    #[must_use]
    pub fn app_window_layout(&self) -> AppWindowLayout {
        AppWindowLayout {
            window_corner_radius_px: self
                .styling_controls
                .corner_radius
                .expanding_slider
                .synced_value
                .reported_value(),
            gaps_px: self
                .styling_controls
                .gaps
                .expanding_slider
                .synced_value
                .reported_value(),
        }
    }

    #[must_use]
    pub fn compositor_styling(&self) -> CompositorStyling {
        CompositorStyling {
            blur_depth: self.styling_controls.blur_depth,
            layout: self.app_window_layout(),
        }
    }

    fn requested_layout(&self) -> AppWindowLayout {
        AppWindowLayout {
            window_corner_radius_px: self
                .styling_controls
                .corner_radius
                .expanding_slider
                .synced_value
                .shown_value(),
            gaps_px: self
                .styling_controls
                .gaps
                .expanding_slider
                .synced_value
                .shown_value(),
        }
    }

    fn requested_styling(&self) -> CompositorStyling {
        CompositorStyling {
            blur_depth: self.styling_controls.blur_depth,
            layout: self.requested_layout(),
        }
    }

    pub fn reheat(
        &mut self,
        config: &Config,
        edge_shadow_look: EdgeShadowLook,
        compositor: &CompositorWindowState,
        heat_level_borders: impl FnOnce() -> Vec<HeatLevelBorder>,
        window_heat: impl Fn(WindowId) -> WindowHeat,
    ) -> NodeAction<WindowsMessage> {
        let styling = self.requested_styling();
        let trigger_saved = self
            .styling_controls
            .rules_file
            .adopt_hint_trigger(styling, config.menus.hint_trigger);
        let saved = self.styling_controls.switch_heat.reheat(
            self.styling_controls
                .control_support(StylingControl::SwitchHeatBorders),
            &mut self.styling_controls.rules_file,
            styling,
            &config.theme.palette,
            edge_shadow_look,
            heat_level_borders,
        );
        let retagged = match self
            .styling_controls
            .control_support(StylingControl::SwitchHeatBorders)
        {
            CompositorFeatureSupport::Available => self
                .styling_controls
                .switch_heat
                .retag_windows(compositor, window_heat),
            CompositorFeatureSupport::Missing => NodeAction::None,
        };
        NodeAction::Batch(vec![
            followed_rules_save(trigger_saved),
            followed_rules_save(saved),
            retagged,
        ])
    }

    pub(super) fn adopt_styling(&mut self, styling: CompositorStyling) {
        self.styling_controls.blur_depth = styling.blur_depth;
        self.styling_controls
            .corner_radius
            .update(ControlMessage::Sample(
                styling.layout.window_corner_radius_px,
            ));
        self.styling_controls
            .gaps
            .update(ControlMessage::Sample(styling.layout.gaps_px));
    }

    pub(super) fn adopt_loaded_styling(
        &mut self,
        styling: CompositorStyling,
    ) -> NodeAction<WindowsMessage> {
        self.adopt_styling(styling);
        let saved = self.styling_controls.rules_file.styling_loaded(styling);
        followed_rules_save(saved)
    }

    pub(super) fn adopt_modifier_bind_support(
        &mut self,
        modifier_bind_support: ModifierBindSupport,
    ) -> NodeAction<WindowsMessage> {
        let saved = self
            .styling_controls
            .rules_file
            .adopt_modifier_bind_support(self.requested_styling(), modifier_bind_support);
        followed_rules_save(saved)
    }

    pub(super) fn save_rules(&mut self) -> NodeAction<WindowsMessage> {
        let saved = self
            .styling_controls
            .rules_file
            .save(self.requested_styling());
        followed_rules_save(saved)
    }

    pub(super) fn adopt_rendered_rules(
        &mut self,
        rendered: Result<String, String>,
    ) -> NodeAction<WindowsMessage> {
        let saved = self.styling_controls.rules_file.adopt_rendered(rendered);
        followed_rules_save(saved)
    }

    pub(super) fn persist_committed_slider(
        &mut self,
        key: WindowStylingIndicatorKey,
        value: f32,
    ) -> NodeAction<WindowsMessage> {
        let layout_saved = Task::perform(
            sqlite_compositor_styling::save_layout(self.requested_layout()),
            move |written| {
                WindowsMessage::Indicator(controlled_setting(
                    key,
                    ControlMessage::Persisted {
                        value,
                        write_outcome: written_outcome(written),
                    },
                ))
            },
        );
        NodeAction::Batch(vec![NodeAction::Run(layout_saved), self.save_rules()])
    }

    pub(super) fn finish_rules_write(
        &mut self,
        written: Result<(), io::ErrorKind>,
    ) -> NodeAction<WindowsMessage> {
        let reloaded = match written {
            Ok(()) => NodeAction::Shell(ShellRequest::CompositorLogged(
                CompositorRequest::ReloadConfig,
            )),
            Err(kind) => {
                tracing::warn!(
                    path = %self.styling_controls.rules_file.path.display(),
                    error = %kind,
                    "compositor rules not written"
                );
                NodeAction::None
            }
        };
        let next_write =
            followed_rules_save(Ok(self.styling_controls.rules_file.finish_write(written)));
        NodeAction::Batch(vec![reloaded, next_write])
    }
}
