use sottomano_menus::{
    group_indicators::panel_node::{NodeAlerts, PanelNode},
    group_menus::group_menu_state::GroupMenuTopic,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};

use crate::desktop_shell::DesktopShell;

const fn coarse_alert_families(topic: GroupMenuTopic) -> &'static [IndicatorGroupFamily] {
    match topic {
        GroupMenuTopic::Hardware => &[
            IndicatorGroupFamily::Compute,
            IndicatorGroupFamily::Gpu,
            IndicatorGroupFamily::MemoryBoard,
            IndicatorGroupFamily::Power,
        ],
        GroupMenuTopic::Storage => &[
            IndicatorGroupFamily::PhysicalDrive,
            IndicatorGroupFamily::StorageSpace,
        ],
        GroupMenuTopic::Services => &[
            IndicatorGroupFamily::SystemdManager,
            IndicatorGroupFamily::ClaudeUsage,
            IndicatorGroupFamily::CopilotUsage,
            IndicatorGroupFamily::OpenRouterCredit,
        ],
        GroupMenuTopic::Agenda => &[
            IndicatorGroupFamily::SessionFocus,
            IndicatorGroupFamily::Weather,
            IndicatorGroupFamily::Caldav,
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
        let families = coarse_alert_families(topic);
        if families.is_empty() {
            return NodeAlerts::default();
        }
        let menu_node = match topic {
            GroupMenuTopic::Gaming => self.topic_group_menu_of(topic, move || {
                self.panel_contents
                    .panel_menus
                    .gaming
                    .gamepad_group
                    .group_contents(&self.config.panel_menus.gaming.gamepad, self.clock)
            }),
            GroupMenuTopic::Hardware
            | GroupMenuTopic::Storage
            | GroupMenuTopic::Network
            | GroupMenuTopic::Agenda
            | GroupMenuTopic::Media
            | GroupMenuTopic::Display
            | GroupMenuTopic::Virtualization
            | GroupMenuTopic::Services
            | GroupMenuTopic::Session
            | GroupMenuTopic::Settings
            | GroupMenuTopic::Applications
            | GroupMenuTopic::WindowMenuBar
            | GroupMenuTopic::SessionPower => self.topic_group_menu(topic),
        };
        menu_node
            .children()
            .into_iter()
            .filter(|group| families.contains(&group.identity().family))
            .flat_map(|group| group.children())
            .map(|row| row.alerts(clock))
            .collect()
    }
}
