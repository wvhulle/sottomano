use sottomano_menus::{
    group_indicators::panel_node::NodeAlerts, group_menus::group_menu_state::GroupMenuTopic,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};

use crate::desktop_shell::DesktopShell;

pub(crate) const fn handle_alert_families(
    topic: GroupMenuTopic,
) -> &'static [IndicatorGroupFamily] {
    match topic {
        GroupMenuTopic::Hardware => &[
            IndicatorGroupFamily::Compute,
            IndicatorGroupFamily::Gpu,
            IndicatorGroupFamily::MemoryBoard,
            IndicatorGroupFamily::Power,
        ],
        GroupMenuTopic::Storage => &[
            IndicatorGroupFamily::StorageSpace,
            IndicatorGroupFamily::PhysicalDrive,
        ],
        GroupMenuTopic::Services => &[
            IndicatorGroupFamily::ClaudeUsage,
            IndicatorGroupFamily::CopilotUsage,
            IndicatorGroupFamily::OpenRouterCredit,
            IndicatorGroupFamily::SystemdManager,
        ],
        GroupMenuTopic::Agenda => &[
            IndicatorGroupFamily::Caldav,
            IndicatorGroupFamily::Weather,
            IndicatorGroupFamily::SessionFocus,
        ],
        GroupMenuTopic::Network => &[IndicatorGroupFamily::Reachability],
        GroupMenuTopic::Gaming => &[IndicatorGroupFamily::Gamepad],
        GroupMenuTopic::Media
        | GroupMenuTopic::Display
        | GroupMenuTopic::Virtualization
        | GroupMenuTopic::Session
        | GroupMenuTopic::Settings
        | GroupMenuTopic::Applications
        | GroupMenuTopic::WindowMenuBar
        | GroupMenuTopic::SessionPower => &[],
    }
}

impl DesktopShell {
    pub(crate) fn handle_alerts(&self, topic: GroupMenuTopic, clock: Clock) -> NodeAlerts {
        let config = &self.config;
        let menus = &self.panel_contents.panel_menus;
        match topic {
            GroupMenuTopic::Hardware => menus.hardware.handle_alerts(config, clock),
            GroupMenuTopic::Storage => menus.storage.handle_alerts(config, clock),
            GroupMenuTopic::Services => menus.services.handle_alerts(config, clock),
            GroupMenuTopic::Agenda => menus.agenda.handle_alerts(config, clock),
            GroupMenuTopic::Network => menus.network.handle_alerts(config.calendar.locale, clock),
            GroupMenuTopic::Gaming => menus.gaming.handle_alerts(config.calendar.locale, clock),
            GroupMenuTopic::Media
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
