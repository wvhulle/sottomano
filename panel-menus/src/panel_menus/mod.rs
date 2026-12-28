use sottomano_bottom_end_zone::session_menu::SessionParentState;
use sottomano_bottom_start_zone::applications_menu::ApplicationsFromParent;
use sottomano_surfaces::{
    notification_toasts::toast_preferences::ToastArrangement,
    window_list::workspace_window_rows::WindowList,
    workspace_switcher::switcher_state::WorkspaceSwitcher,
};
use sottomano_system_readings::desktop_windows_apps::window_edge_placement::Placement;
use sottomano_top_center_zone::agenda_menu::{
    AgendaParentState, notification_group::pending_notifications::NotificationStatus,
};
use sottomano_top_end_zone::TopEndParentState;
pub mod listed_menus;
mod menu_lookup;
pub mod menu_routing;
pub mod panel_alerts;
pub mod shared_menu_state;
pub mod theme_adoption;
pub mod window_menu_bar;

use std::collections::HashMap;

use sottomano_bottom_end_zone::BottomEndZone;
use sottomano_bottom_start_zone::{
    BottomStartParentState, BottomStartZone, settings_menu::SettingsParentState,
};
use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_panel_nodes::group_menus::group_menu_presentation::MenuBehaviour;
use sottomano_surfaces::{
    background_runtime::clock::Clock, icon_catalog::drawable_icon_catalog::IconCatalog,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_system_readings::desktop_windows_apps::desktop_entries::DesktopEntries;
use sottomano_toml_config::{Config, SecretPaths};
use sottomano_top_center_zone::TopCenterZone;
use sottomano_top_end_zone::TopEndZone;
use sottomano_top_start_zone::TopStartZone;

use self::shared_menu_state::SharedMenuState;

#[derive(Clone, Copy)]
pub struct ShellReadings<'shell> {
    pub desktop_entries: &'shell DesktopEntries,
    pub icon_catalog: &'shell IconCatalog,
    pub outputs: &'shell HashMap<String, OutputInfo>,
    pub window_placement: &'shell Placement,
    pub notification_status: NotificationStatus,
    pub workspace_switcher: &'shell WorkspaceSwitcher,
    pub window_list: &'shell WindowList,
    pub toast_arrangement: ToastArrangement,
    pub menu_behaviour: MenuBehaviour,
    pub menu_output: &'shell str,
}

impl<'shell> ShellReadings<'shell> {
    #[must_use]
    pub fn top_end_state(self, shared_state: &'shell SharedMenuState) -> TopEndParentState<'shell> {
        TopEndParentState {
            gaming_readings: &shared_state.gaming_readings,
            audio_session: &shared_state.audio_session,
            camera_holders: &shared_state.camera_holders,
            dark_mode: &shared_state.dark_mode.readings,
            idle_chain: shared_state.idle_control.chain_state.idle_chain(),
            desktop_entries: self.desktop_entries,
            outputs: self.outputs,
            icon_catalog: self.icon_catalog,
        }
    }

    #[must_use]
    pub const fn agenda_state(
        self,
        shared_state: &'shell SharedMenuState,
        clock: Clock,
    ) -> AgendaParentState<'shell> {
        AgendaParentState {
            quiet_schedule: &shared_state.quiet_schedule,
            session_focus: &shared_state.session_focus,
            location: &shared_state.location,
            notification_status: self.notification_status,
            clock,
        }
    }

    #[must_use]
    pub fn bottom_start_state(
        self,
        shared_state: &'shell SharedMenuState,
    ) -> BottomStartParentState<'shell> {
        let launcher_options = shared_state.shell_settings.launcher;
        BottomStartParentState {
            applications: ApplicationsFromParent {
                app_launches: &shared_state.app_launches,
                open_app_listing: launcher_options.open_app_listing,
                category_app_order: launcher_options.category_app_order,
                icon_catalog: self.icon_catalog,
                output: self.menu_output,
            },
            settings: SettingsParentState {
                shell_settings: &shared_state.shell_settings,
                scheme: shared_state.dark_mode.scheme(),
                workspace_switcher: self.workspace_switcher,
                window_list: self.window_list,
                toast_arrangement: self.toast_arrangement,
                menu_behaviour: self.menu_behaviour,
                menu_bar: shared_state.window_menu_bar.switch_input(),
            },
        }
    }

    #[must_use]
    pub const fn session_state(
        self,
        shared_state: &'shell SharedMenuState,
    ) -> SessionParentState<'shell> {
        SessionParentState {
            chain_state: &shared_state.idle_control.chain_state,
            tray: &shared_state.tray,
            icon_catalog: self.icon_catalog,
            window_placement: self.window_placement,
        }
    }
}

pub struct PanelMenus {
    pub shared_state: SharedMenuState,
    pub top_start: TopStartZone,
    pub top_center: TopCenterZone,
    pub top_end: TopEndZone,
    pub bottom_start: BottomStartZone,
    pub bottom_end: BottomEndZone,
}

impl PanelMenus {
    #[must_use]
    pub fn new(
        config: &Config,
        secrets: &SecretPaths,
        compositor_rules: CompositorRulesFile,
        clock: Clock,
    ) -> Self {
        Self {
            shared_state: SharedMenuState::new(config, compositor_rules, clock),
            top_start: TopStartZone::from(secrets),
            top_center: TopCenterZone::new(config, secrets),
            top_end: TopEndZone::new(config, secrets),
            bottom_start: BottomStartZone::default(),
            bottom_end: BottomEndZone::from(secrets),
        }
    }
}
