pub mod app_launcher_menu_entries;
pub mod appearance_adoption;
pub mod menu_routing;
pub mod panel_alerts;
pub mod window_menu_bar;

use situo_location_proxy::LocationUpdate;
use sottomano_bottom_end_zone::{
    BottomEndZone, services_menu::ServicesMenu, session_menu::SessionMenu,
    virtualization_menu::VirtualizationMenu,
};
use sottomano_bottom_start_zone::{BottomStartZone, settings_menu::SettingsMenu};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::latest_source_value::LatestSourceValue,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_toml_config::{Config, SecretPaths};
use sottomano_top_center_zone::{TopCenterZone, agenda_menu::AgendaMenu};
use sottomano_top_end_zone::{
    TopEndZone,
    display_menu::DisplayMenu,
    gaming_menu::{GamingMenu, gamepad_group::NetworkLinkReadings},
    home_menu::HomeMenu,
    media_menu::MediaMenu,
    session_power_menu::SessionPowerMenu,
};
use sottomano_top_start_zone::{
    TopStartZone, hardware_menu::HardwareMenu, network_menu::NetworkMenu, storage_menu::StorageMenu,
};

pub struct PanelMenus {
    pub location: LatestSourceValue<LocationUpdate>,
    pub top_start: TopStartZone,
    pub top_center: TopCenterZone,
    pub top_end: TopEndZone,
    pub bottom_start: BottomStartZone,
    pub bottom_end: BottomEndZone,
}

impl PanelMenus {
    #[must_use]
    pub fn network_links(&self) -> NetworkLinkReadings<'_> {
        NetworkLinkReadings {
            wifi: &self.top_start.network.wifi_adapters.discovery,
            ethernet: &self.top_start.network.ethernet_ports.discovery,
            kernel_errors: &self.top_start.network.bluetooth_adapters.kernel_errors,
        }
    }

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
            location: LatestSourceValue::default(),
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
                settings: SettingsMenu::new(compositor_rules),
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
