use iced::Task;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
    shell_theme::{
        indicator_state::{Activity, IndicatorState},
        shell_layer_appearance::ShellLayer,
    },
    workspace_switcher::{
        empty_workspace_folding::EmptyWorkspaces,
        switcher_state::{WorkspaceSwitcher, WorkspaceSwitcherMessage, WorkspacesPlacement},
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_group_content::{
            ExpansionChange, IndicatorGroupContent, IndicatorGroupExpansion,
            IndicatorGroupExpansionMessage, IndicatorListing,
        },
        toggle_control::{IconToggle, SwitchPosition, SwitchPresses},
    },
    panel_menus::{
        menu_update::{MenuUpdate, ShellRequest},
        settings_menu::layer_appearance_controls::{AppearanceMessage, LayerAppearanceControls},
    },
};

impl From<WorkspacesPlacement> for SwitchPosition {
    fn from(placement: WorkspacesPlacement) -> Self {
        match placement {
            WorkspacesPlacement::Sidebar => SwitchPosition::On,
            WorkspacesPlacement::BottomPanel => SwitchPosition::Off,
        }
    }
}

fn workspaces_sidebar_toggle(placement: WorkspacesPlacement) -> IconToggle {
    IconToggle::new(
        "Workspaces sidebar",
        Phosphor::SidebarSimple(Weight::Regular),
        placement,
        SwitchPresses {
            turning_on: "move workspaces to a sidebar on the left edge",
            turning_off: "move workspaces inline into the bottom panel",
        },
    )
}

impl From<EmptyWorkspaces> for SwitchPosition {
    fn from(empty_workspaces_mode: EmptyWorkspaces) -> Self {
        match empty_workspaces_mode {
            EmptyWorkspaces::Folded => SwitchPosition::On,
            EmptyWorkspaces::Shown => SwitchPosition::Off,
        }
    }
}

fn auto_collapse_workspaces_toggle(empty_workspaces_mode: EmptyWorkspaces) -> IconToggle {
    IconToggle::new(
        "Auto-collapse unused workspaces",
        Phosphor::CaretUp(Weight::Regular),
        empty_workspaces_mode,
        SwitchPresses {
            turning_on: "fold empty workspaces away while they are unused",
            turning_off: "keep empty workspaces listed",
        },
    )
}

#[derive(Debug, Clone)]
pub enum SidebarSettingsMessage {
    Expansion(IndicatorGroupExpansionMessage),
    ToggleWorkspacesPlacement,
    ToggleEmptyWorkspaces,
    Appearance(AppearanceMessage),
}

pub struct SidebarSettingsGroup {
    expansion: IndicatorGroupExpansion,
    pub layer: LayerAppearanceControls,
}

impl Default for SidebarSettingsGroup {
    fn default() -> Self {
        Self {
            expansion: IndicatorGroupExpansion::default(),
            layer: LayerAppearanceControls::new(ShellLayer::Sidebar),
        }
    }
}

impl SidebarSettingsGroup {
    pub fn load() -> Task<SidebarSettingsMessage> {
        LayerAppearanceControls::load(ShellLayer::Sidebar).map(SidebarSettingsMessage::Appearance)
    }

    pub fn collapse(&mut self) {
        if self.expansion.collapse() == ExpansionChange::JustCollapsed {
            self.layer.close();
        }
    }

    pub fn update(
        &mut self,
        settings_message: SidebarSettingsMessage,
    ) -> MenuUpdate<SidebarSettingsMessage> {
        match settings_message {
            SidebarSettingsMessage::Expansion(expansion_message) => {
                if self.expansion.update(expansion_message) == ExpansionChange::JustCollapsed {
                    self.layer.close();
                }
                Task::none().into()
            }
            SidebarSettingsMessage::ToggleWorkspacesPlacement => {
                ShellRequest::WorkspaceSwitcher(WorkspaceSwitcherMessage::TogglePlacement).into()
            }
            SidebarSettingsMessage::ToggleEmptyWorkspaces => {
                ShellRequest::WorkspaceSwitcher(WorkspaceSwitcherMessage::ToggleEmptyWorkspaces)
                    .into()
            }
            SidebarSettingsMessage::Appearance(appearance_message) => self
                .layer
                .update(appearance_message)
                .map(SidebarSettingsMessage::Appearance)
                .into(),
        }
    }

    pub fn group_content<'view>(
        &'view self,
        config: &'view Config,
        workspace_switcher: &WorkspaceSwitcher,
    ) -> IndicatorGroupContent<'view> {
        let mut rows = vec![GroupIndicator::toggle(
            workspaces_sidebar_toggle(workspace_switcher.placement),
            SidebarSettingsMessage::ToggleWorkspacesPlacement,
        )];
        if workspace_switcher.placement == WorkspacesPlacement::Sidebar {
            rows.extend(
                self.layer
                    .indicators(config, SidebarSettingsMessage::Appearance),
            );
        }
        rows.push(GroupIndicator::toggle(
            auto_collapse_workspaces_toggle(workspace_switcher.empty_workspace_folding.mode),
            SidebarSettingsMessage::ToggleEmptyWorkspaces,
        ));
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::SidebarSettings,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::SidebarSettings.title(),
                Phosphor::Sidebar(Weight::Regular).into(),
                IndicatorState {
                    activity: Activity::On,
                    severity: Severity::Normal,
                },
            ),
            &self.expansion,
            SidebarSettingsMessage::Expansion,
            IndicatorListing::Listed(rows),
        )
    }
}
