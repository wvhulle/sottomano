use sottomano_menus::{
    group_indicators::panel_node::NodeAlerts, group_menus::group_menu_state::GroupMenuTopic,
};
use sottomano_surfaces::background_runtime::clock::Clock;

use crate::desktop_shell::DesktopShell;

impl DesktopShell {
    pub(crate) fn handle_alerts(&self, topic: GroupMenuTopic, clock: Clock) -> NodeAlerts {
        let config = &self.config;
        let locale = config.calendar.locale;
        let menus = &self.panel_contents.panel_menus;
        match topic {
            GroupMenuTopic::Hardware => [
                menus.hardware.compute_group.handle_alerts(locale, clock),
                menus.hardware.gpu_group.handle_alerts(locale, clock),
                menus
                    .hardware
                    .memory_board_group
                    .handle_alerts(locale, clock),
                menus.hardware.power_group.handle_alerts(
                    locale,
                    &config.panel_menus.hardware.power.sounds,
                    clock,
                ),
            ]
            .into_iter()
            .collect(),
            GroupMenuTopic::Storage => [
                menus
                    .storage
                    .storage_space_group
                    .handle_alerts(locale, clock),
                menus
                    .storage
                    .physical_drive_group
                    .handle_alerts(locale, clock),
            ]
            .into_iter()
            .collect(),
            GroupMenuTopic::Services => menus
                .services
                .systemd_manager_group
                .handle_alerts(config, clock),
            GroupMenuTopic::Network => menus
                .network
                .reachability_group
                .handle_alerts(locale, clock),
            GroupMenuTopic::Agenda
            | GroupMenuTopic::Gaming
            | GroupMenuTopic::Media
            | GroupMenuTopic::Display
            | GroupMenuTopic::Virtualization
            | GroupMenuTopic::Session
            | GroupMenuTopic::Settings
            | GroupMenuTopic::Applications
            | GroupMenuTopic::WindowMenuBar
            | GroupMenuTopic::SessionPower => NodeAlerts::default(),
        }
    }
}
