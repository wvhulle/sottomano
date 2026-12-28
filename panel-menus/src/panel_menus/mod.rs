use sottomano_bottom_end_zone::session_menu::SessionParentState;
use sottomano_bottom_start_zone::applications_menu::ApplicationsFromParent;
use sottomano_shell_themes::theme_overrides::LayerOverrides;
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

use sottomano_bottom_end_zone::{
    BottomEndZone, services_menu::ServicesMenu, session_menu::SessionMenu,
    virtualization_menu::VirtualizationMenu,
};
use sottomano_bottom_start_zone::{
    BottomStartParentState, BottomStartZone,
    applications_menu::ApplicationsMenu,
    settings_menu::{SettingsMenu, SettingsParentState},
};
use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_surfaces::{
    background_runtime::clock::Clock, icon_catalog::drawable_icon_catalog::IconCatalog,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_system_readings::desktop_windows_apps::desktop_entries::DesktopEntries;
use sottomano_toml_config::{Config, SecretPaths};
use sottomano_top_center_zone::{TopCenterZone, agenda_menu::AgendaMenu};
use sottomano_top_end_zone::{
    TopEndZone, display_menu::DisplayMenu, gaming_menu::GamingMenu, home_menu::HomeMenu,
    media_menu::MediaMenu, session_power_menu::SessionPowerMenu,
};
use sottomano_top_start_zone::{
    TopStartZone, hardware_menu::HardwareMenu, network_menu::NetworkMenu, storage_menu::StorageMenu,
};

use self::shared_menu_state::SharedMenuState;

#[derive(Clone, Copy)]
pub struct ShellReadings<'shell> {
    pub desktop_entries: &'shell DesktopEntries,
    pub icon_catalog: &'shell IconCatalog,
    pub outputs: &'shell HashMap<String, OutputInfo>,
    pub window_placement: &'shell Placement,
    pub notification_status: NotificationStatus,
    pub menu_overrides: LayerOverrides,
    pub workspace_switcher: &'shell WorkspaceSwitcher,
    pub window_list: &'shell WindowList,
    pub toast_arrangement: ToastArrangement,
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
                menu_overrides: self.menu_overrides,
                workspace_switcher: self.workspace_switcher,
                window_list: self.window_list,
                toast_arrangement: self.toast_arrangement,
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
        secrets: SecretPaths,
        compositor_rules: CompositorRulesFile,
        clock: Clock,
    ) -> Self {
        let agenda = AgendaMenu::new(config, &secrets);
        let display = DisplayMenu::new(config, &secrets);
        Self {
            shared_state: SharedMenuState::new(config, compositor_rules, clock),
            top_start: TopStartZone {
                hardware: HardwareMenu::default(),
                storage: StorageMenu::default(),
                network: NetworkMenu::new(secrets.tailscale_api_token),
            },
            top_center: TopCenterZone { agenda },
            top_end: TopEndZone {
                display,
                media: MediaMenu::default(),
                gaming: GamingMenu::default(),
                home: HomeMenu::new(secrets.home_assistant_token),
                session_power: SessionPowerMenu::default(),
            },
            bottom_start: BottomStartZone {
                applications: ApplicationsMenu::default(),
                settings: SettingsMenu::default(),
            },
            bottom_end: BottomEndZone {
                virtualization: VirtualizationMenu::default(),
                services: ServicesMenu::new(
                    secrets.claude_code_oauth,
                    secrets.gh_auth_token,
                    secrets.openrouter_management,
                ),
                session: SessionMenu::default(),
            },
        }
    }
}
