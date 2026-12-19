use iced::Task;
use sottomano_compositor_model::{
    compositor_backend::CompositorFeatureSupport,
    compositor_ids::WindowId,
    compositor_requests::CompositorRequest,
    compositor_styling_model::{
        CompositorStyling, EdgeShadowLook, HeatLevelBorder, SwitchHeat, WindowHeat,
    },
    compositor_window_state::CompositorWindowState,
};
use sottomano_panel_nodes::{
    group_indicators::{node_tree::NodeAction, toggle_control::SwitchPosition},
    menu_update::ShellRequest,
};
use sottomano_surfaces::background_runtime::{
    background_work::logged_failure_task,
    sqlite_singleton_flag,
    sqlite_singleton_flag::{SingletonFlag, SingletonFlagState},
};
use sottomano_system_commands::compositor_rule_files::{
    CompositorRulesFile, RulesSaveError, SaveStep,
};
use sottomano_toml_config::theme::palette::Palette;

use crate::settings_menu::compositor_styling_group::CompositorStylingMessage;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SwitchHeatVisibility {
    #[default]
    Shown,
    Hidden,
}

impl SingletonFlagState for SwitchHeatVisibility {
    const STORED_FLAG: SingletonFlag = SingletonFlag::SwitchHeatBorders;
    const STORED_AS_SET: Self = SwitchHeatVisibility::Shown;
    const STORED_AS_CLEARED: Self = SwitchHeatVisibility::Hidden;
}

impl SwitchHeatVisibility {
    const fn toggled(self) -> Self {
        match self {
            SwitchHeatVisibility::Shown => SwitchHeatVisibility::Hidden,
            SwitchHeatVisibility::Hidden => SwitchHeatVisibility::Shown,
        }
    }
}

impl From<SwitchHeatVisibility> for SwitchPosition {
    fn from(heat_visibility: SwitchHeatVisibility) -> Self {
        match heat_visibility {
            SwitchHeatVisibility::Shown => SwitchPosition::On,
            SwitchHeatVisibility::Hidden => SwitchPosition::Off,
        }
    }
}

#[derive(Debug, Default)]
pub struct SwitchHeatBorders {
    pub(super) heat_visibility: SwitchHeatVisibility,
}

impl SwitchHeatBorders {
    pub(super) fn load() -> Task<CompositorStylingMessage> {
        Task::perform(
            sqlite_singleton_flag::load(SwitchHeatVisibility::default()),
            CompositorStylingMessage::SwitchHeatLoaded,
        )
    }

    pub(super) fn flip<Message: Send + 'static>(&mut self) -> Task<Message> {
        self.heat_visibility = self.heat_visibility.toggled();
        logged_failure_task(
            "switch heat borders: save".to_owned(),
            sqlite_singleton_flag::save(self.heat_visibility),
        )
    }

    pub(super) fn adopt_loaded(&mut self, heat_visibility: SwitchHeatVisibility) {
        self.heat_visibility = heat_visibility;
    }

    pub(super) fn reheat(
        &self,
        heat_support: CompositorFeatureSupport,
        rules_file: &mut CompositorRulesFile,
        styling: CompositorStyling,
        palette: &Palette,
        edge_shadow_look: EdgeShadowLook,
        heat_level_borders: impl FnOnce() -> Vec<HeatLevelBorder>,
    ) -> Result<SaveStep, RulesSaveError> {
        let switch_heat = match heat_support {
            CompositorFeatureSupport::Missing => SwitchHeat::Hidden,
            CompositorFeatureSupport::Available => match self.heat_visibility {
                SwitchHeatVisibility::Shown => SwitchHeat::Shown {
                    focus_ring_color: format!("{:x}", palette.primary.to_rgba8()),
                    neutral_border_color: format!("{:x}", palette.background.to_rgba8()),
                    level_borders: heat_level_borders(),
                },
                SwitchHeatVisibility::Hidden => SwitchHeat::Hidden,
            },
        };
        rules_file.reheat(styling, switch_heat, edge_shadow_look)
    }

    pub(super) fn retag_windows<Message>(
        &self,
        compositor: &CompositorWindowState,
        window_heat: impl Fn(WindowId) -> WindowHeat,
    ) -> NodeAction<Message> {
        NodeAction::Batch(
            compositor
                .windows
                .values()
                .filter_map(|window| {
                    let heat = match self.heat_visibility {
                        SwitchHeatVisibility::Shown => window_heat(window.id),
                        SwitchHeatVisibility::Hidden => WindowHeat::Cold,
                    };
                    let heat_tags = heat.retagged(&window.tags);
                    (heat_tags != window.tags).then(|| {
                        NodeAction::Shell(ShellRequest::CompositorLogged(
                            CompositorRequest::RetagWindow {
                                window: window.id,
                                untagged_names: window
                                    .tags
                                    .difference(&heat_tags)
                                    .cloned()
                                    .collect(),
                                tagged_names: heat_tags.difference(&window.tags).cloned().collect(),
                            },
                        ))
                    })
                })
                .collect(),
        )
    }
}
