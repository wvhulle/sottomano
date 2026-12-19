pub mod sqlite_compositor_styling;
pub mod styling_group_node;
pub mod switch_heat_borders;

use std::io;

use iced::Task;
use sottomano_compositor_model::{
    compositor_backend::CompositorFeatureSupport,
    compositor_ids::WindowId,
    compositor_requests::CompositorRequest,
    compositor_styling_model::{
        AppWindowLayout, CompositorStyling, EdgeShadowLook, HeatLevelBorder, ModifierBindSupport,
        ShellBlurDepth, StylingControl, WindowHeat,
    },
    compositor_window_state::CompositorWindowState,
};
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{GroupState, IndicatorState, NodeAction, NodeStateMessage},
        slider_control::{ControlMessage, ControlWriteFailure, SliderControl},
        toggle_control::SwitchPresses,
    },
    menu_update::ShellRequest,
    setting_rows::{
        setting_slider_row::{SettingSliderRow, SliderRowMessage},
        setting_switch_row::{SettingSwitchRow, SwitchRowMessage},
    },
};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};
use sottomano_system_commands::compositor_rule_files::{
    CompositorRulesFile, RulesSaveError, SaveStep,
};
use sottomano_system_readings::sqlite_state_store::StoreError;
use sottomano_toml_config::Config;

use crate::settings_menu::compositor_styling_group::switch_heat_borders::{
    SwitchHeatBorders, SwitchHeatVisibility,
};

const XRAY_NAME: &str = "X-ray";
const SWITCH_HEAT_NAME: &str = "Switch heat";

#[derive(Debug, Clone)]
pub enum CompositorStylingMessage {
    CornerRadius(SliderRowMessage),
    Gaps(SliderRowMessage),
    Xray(SwitchRowMessage),
    SwitchHeat(SwitchRowMessage),
    SwitchHeatLoaded(SwitchHeatVisibility),
    WindowTaggingProbed(CompositorFeatureSupport),
    ModifierBindSupportProbed(ModifierBindSupport),
    StylingLoaded(CompositorStyling),
    RulesRendered(Result<String, String>),
    RulesWritten(Result<(), io::ErrorKind>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CompositorStylingMessage {
    fn from(message: NodeStateMessage) -> Self {
        CompositorStylingMessage::State(message)
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum CommittedSlider {
    CornerRadius(f32),
    Gaps(f32),
}

impl CommittedSlider {
    fn persisted(self, write_outcome: Result<(), ControlWriteFailure>) -> CompositorStylingMessage {
        match self {
            Self::CornerRadius(value) => CompositorStylingMessage::CornerRadius(
                SliderRowMessage::Control(ControlMessage::Persisted {
                    value,
                    write_outcome,
                }),
            ),
            Self::Gaps(value) => CompositorStylingMessage::Gaps(SliderRowMessage::Control(
                ControlMessage::Persisted {
                    value,
                    write_outcome,
                },
            )),
        }
    }
}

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

fn followed_rules_save(
    saved: Result<SaveStep, RulesSaveError>,
) -> NodeAction<CompositorStylingMessage> {
    match saved {
        Ok(SaveStep::StartWrite(rules_write)) => NodeAction::Run(Task::perform(
            rules_write.run(),
            CompositorStylingMessage::RulesWritten,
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

pub struct CompositorStylingGroup {
    pub rules_file: CompositorRulesFile,
    pub blur_depth: ShellBlurDepth,
    pub corner_radius: SettingSliderRow,
    pub gaps: SettingSliderRow,
    pub xray: SettingSwitchRow<ShellBlurDepth>,
    pub switch_heat_row: SettingSwitchRow<SwitchHeatVisibility>,
    pub(super) switch_heat: SwitchHeatBorders,
    pub(super) window_tagging: CompositorFeatureSupport,
    pub state: GroupState,
}

impl CompositorStylingGroup {
    #[must_use]
    pub fn new(rules_file: CompositorRulesFile) -> Self {
        let defaults = CompositorStyling::default();
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::CompositorStyling,
        ));
        let slider_row = |slider: SliderControl| SettingSliderRow {
            state: IndicatorState::from(state.row_key(&NodeName::Named(slider.name.clone()))),
            slider,
        };
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        let mut compositor_styling_group = Self {
            rules_file,
            blur_depth: defaults.blur_depth,
            corner_radius: slider_row(
                SliderControl::new(
                    "Window corner radius",
                    0.0..=24.0,
                    Phosphor::FrameCorners(Weight::Regular),
                )
                .icon_only()
                .readout(|value, _| format!("{} px", value.round())),
            ),
            gaps: slider_row(
                SliderControl::new(
                    "Window gaps",
                    0.0..=48.0,
                    Phosphor::Columns(Weight::Regular),
                )
                .icon_only()
                .readout(|value, _| format!("{} px", value.round())),
            ),
            xray: SettingSwitchRow {
                name: XRAY_NAME,
                glyph: |_| Phosphor::Eye(Weight::Regular),
                state: row_state(XRAY_NAME),
                presses: SwitchPresses {
                    turning_on: "blur only the wallpaper, hiding windows behind the shell",
                    turning_off: "blur the windows behind the shell too",
                },
            },
            switch_heat_row: SettingSwitchRow {
                name: SWITCH_HEAT_NAME,
                glyph: |_| Phosphor::Fire(Weight::Regular),
                state: row_state(SWITCH_HEAT_NAME),
                presses: SwitchPresses {
                    turning_on: "tint each window's border warmer the more often you return to \
                                 it, and ring the focused window",
                    turning_off: "keep the compositor's own borders and focus ring",
                },
            },
            switch_heat: SwitchHeatBorders::default(),
            window_tagging: CompositorFeatureSupport::Missing,
            state,
        };
        compositor_styling_group.adopt_styling(defaults);
        compositor_styling_group
    }

    pub fn load(&self) -> Task<CompositorStylingMessage> {
        Task::batch([
            SwitchHeatBorders::load(),
            Task::perform(
                sqlite_compositor_styling::load(),
                CompositorStylingMessage::StylingLoaded,
            ),
        ])
    }

    #[must_use]
    pub fn app_window_layout(&self) -> AppWindowLayout {
        AppWindowLayout {
            window_corner_radius_px: self
                .corner_radius
                .slider
                .expanding_slider
                .synced_value
                .reported_value(),
            gaps_px: self
                .gaps
                .slider
                .expanding_slider
                .synced_value
                .reported_value(),
        }
    }

    #[must_use]
    pub fn compositor_styling(&self) -> CompositorStyling {
        CompositorStyling {
            blur_depth: self.blur_depth,
            layout: self.app_window_layout(),
        }
    }

    fn requested_layout(&self) -> AppWindowLayout {
        AppWindowLayout {
            window_corner_radius_px: self
                .corner_radius
                .slider
                .expanding_slider
                .synced_value
                .shown_value(),
            gaps_px: self.gaps.slider.expanding_slider.synced_value.shown_value(),
        }
    }

    fn requested_styling(&self) -> CompositorStyling {
        CompositorStyling {
            blur_depth: self.blur_depth,
            layout: self.requested_layout(),
        }
    }

    pub(super) fn control_support(&self, control: StylingControl) -> CompositorFeatureSupport {
        match (
            control,
            self.rules_file.facts.control_support.support(control),
        ) {
            (StylingControl::SwitchHeatBorders, CompositorFeatureSupport::Available) => {
                self.window_tagging
            }
            (_, styling_support) => styling_support,
        }
    }

    pub fn reheat(
        &mut self,
        config: &Config,
        edge_shadow_look: EdgeShadowLook,
        compositor: &CompositorWindowState,
        heat_level_borders: impl FnOnce() -> Vec<HeatLevelBorder>,
        window_heat: impl Fn(WindowId) -> WindowHeat,
    ) -> NodeAction<CompositorStylingMessage> {
        let styling = self.requested_styling();
        let trigger_saved = self
            .rules_file
            .adopt_hint_trigger(styling, config.group_menus.hint_trigger);
        let saved = self.switch_heat.reheat(
            self.control_support(StylingControl::SwitchHeatBorders),
            &mut self.rules_file,
            styling,
            &config.theme.palette,
            edge_shadow_look,
            heat_level_borders,
        );
        let retagged = match self.control_support(StylingControl::SwitchHeatBorders) {
            CompositorFeatureSupport::Available => {
                self.switch_heat.retag_windows(compositor, window_heat)
            }
            CompositorFeatureSupport::Missing => NodeAction::None,
        };
        NodeAction::Batch(vec![
            followed_rules_save(trigger_saved),
            followed_rules_save(saved),
            retagged,
        ])
    }

    fn adopt_styling(&mut self, styling: CompositorStyling) {
        self.blur_depth = styling.blur_depth;
        self.corner_radius.slider.update(ControlMessage::Sample(
            styling.layout.window_corner_radius_px,
        ));
        self.gaps
            .slider
            .update(ControlMessage::Sample(styling.layout.gaps_px));
    }

    pub(super) fn adopt_loaded_styling(
        &mut self,
        styling: CompositorStyling,
    ) -> NodeAction<CompositorStylingMessage> {
        self.adopt_styling(styling);
        let saved = self.rules_file.styling_loaded(styling);
        followed_rules_save(saved)
    }

    pub(super) fn adopt_modifier_bind_support(
        &mut self,
        modifier_bind_support: ModifierBindSupport,
    ) -> NodeAction<CompositorStylingMessage> {
        let saved = self
            .rules_file
            .adopt_modifier_bind_support(self.requested_styling(), modifier_bind_support);
        followed_rules_save(saved)
    }

    pub(super) fn save_rules(&mut self) -> NodeAction<CompositorStylingMessage> {
        let saved = self.rules_file.save(self.requested_styling());
        followed_rules_save(saved)
    }

    pub(super) fn adopt_rendered_rules(
        &mut self,
        rendered: Result<String, String>,
    ) -> NodeAction<CompositorStylingMessage> {
        let saved = self.rules_file.adopt_rendered(rendered);
        followed_rules_save(saved)
    }

    pub(super) fn persist_committed_slider(
        &mut self,
        committed: CommittedSlider,
    ) -> NodeAction<CompositorStylingMessage> {
        let layout_saved = Task::perform(
            sqlite_compositor_styling::save_layout(self.requested_layout()),
            move |written| committed.persisted(written_outcome(written)),
        );
        NodeAction::Batch(vec![NodeAction::Run(layout_saved), self.save_rules()])
    }

    pub(super) fn finish_rules_write(
        &mut self,
        written: Result<(), io::ErrorKind>,
    ) -> NodeAction<CompositorStylingMessage> {
        let reloaded = match written {
            Ok(()) => NodeAction::Shell(ShellRequest::CompositorLogged(
                CompositorRequest::ReloadConfig,
            )),
            Err(kind) => {
                tracing::warn!(
                    path = %self.rules_file.path.display(),
                    error = %kind,
                    "compositor rules not written"
                );
                NodeAction::None
            }
        };
        let next_write = followed_rules_save(Ok(self.rules_file.finish_write(written)));
        NodeAction::Batch(vec![reloaded, next_write])
    }
}
