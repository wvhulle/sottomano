pub mod agenda_menu;
pub mod app_launcher_menu;
pub mod appearance_adoption;
mod cross_menu_effects;
pub mod display_menu;
pub mod gaming_menu;
pub mod hardware_menu;
pub mod media_menu;
pub mod menu_routing;
pub mod menu_update;
pub mod network_menu;
pub mod panel_bus_requests;
pub mod services_menu;
pub mod session_menu;
pub mod session_power_menu;
pub mod settings_menu;
pub mod storage_menu;
pub mod virtualization_menu;
pub mod window_menu_bar;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_toml_config::{Config, SecretPaths};

use self::{
    agenda_menu::AgendaMenu, display_menu::DisplayMenu, gaming_menu::GamingMenu,
    hardware_menu::HardwareMenu, media_menu::MediaMenu, network_menu::NetworkMenu,
    services_menu::ServicesMenu, session_menu::SessionMenu, session_power_menu::SessionPowerMenu,
    settings_menu::SettingsMenu, storage_menu::StorageMenu,
    virtualization_menu::VirtualizationMenu,
};

pub struct PanelMenus {
    pub hardware: HardwareMenu,
    pub storage: StorageMenu,
    pub network: NetworkMenu,
    pub agenda: AgendaMenu,
    pub media: MediaMenu,
    pub gaming: GamingMenu,
    pub display: DisplayMenu,
    pub virtualization: VirtualizationMenu,
    pub services: ServicesMenu,
    pub session: SessionMenu,
    pub settings: SettingsMenu,
    pub session_power: SessionPowerMenu,
}

impl PanelMenus {
    #[must_use]
    pub fn new(
        config: &Config,
        secrets: SecretPaths,
        compositor_rules: CompositorRulesFile,
        clock: Clock,
    ) -> Self {
        let agenda = AgendaMenu::new(config, &secrets, clock);
        let display = DisplayMenu::new(config, &secrets, clock);
        Self {
            hardware: HardwareMenu::default(),
            storage: StorageMenu::default(),
            network: NetworkMenu::new(secrets.tailscale_api_token),
            agenda,
            media: MediaMenu::default(),
            gaming: GamingMenu::default(),
            display,
            virtualization: VirtualizationMenu::default(),
            services: ServicesMenu::new(
                secrets.claude_code_oauth,
                secrets.gh_auth_token,
                secrets.openrouter_management,
            ),
            session: SessionMenu::default(),
            settings: SettingsMenu::new(compositor_rules),
            session_power: SessionPowerMenu::default(),
        }
    }

    pub fn adopt_config(&mut self, config: &Config) {
        self.display
            .color_temperature_group
            .adopt_service(&config.launched_programs.color_temperature_service);
    }

    pub fn group_collapsed(&mut self, group: &IndicatorGroupIdentity) {
        match group.family {
            IndicatorGroupFamily::Power => self.hardware.power_group.group_collapsed(),
            IndicatorGroupFamily::QuietSchedule => {
                self.agenda.quiet_schedule_group.group_collapsed();
            }
            IndicatorGroupFamily::Audio => self.media.audio_group.group_collapsed(),
            IndicatorGroupFamily::Monitor => self.display.monitor_group.group_collapsed(),
            IndicatorGroupFamily::DarkMode => self.display.dark_mode_group.group_collapsed(),
            IndicatorGroupFamily::ColorTemperature => {
                self.display.color_temperature_group.group_collapsed();
            }
            IndicatorGroupFamily::IdleTimeouts => {
                self.session.idle_pause_groups.group_collapsed();
            }
            IndicatorGroupFamily::PanelSettings => {
                self.settings.panel_settings_group.group_collapsed();
            }
            IndicatorGroupFamily::SidebarSettings => {
                self.settings.sidebar_settings_group.group_collapsed();
            }
            IndicatorGroupFamily::NotificationSettings => {
                self.settings.notification_settings_group.group_collapsed();
            }
            IndicatorGroupFamily::TooltipSettings => {
                self.settings.tooltip_settings_group.group_collapsed();
            }
            IndicatorGroupFamily::CompositorStyling => {
                self.settings.compositor_styling_group.group_collapsed();
            }
            IndicatorGroupFamily::ScreenEdge => self.settings.screen_edge_group.group_collapsed(),
            _ => {}
        }
    }
}
