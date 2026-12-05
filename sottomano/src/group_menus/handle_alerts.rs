use sottomano_menus::{
    group_indicators::panel_node::{NodeAlerts, NodeKey, NodeOpening, PanelNode},
    group_menus::group_menu_state::{GroupMenuTopic, PanelItems},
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
        let group_menus = &self.panel_contents.group_menus;
        let menu_opening = group_menus.opening(&NodeKey::Menu(topic));
        menu_node
            .children()
            .into_iter()
            .filter(|group| families.contains(&group.identity().family))
            .filter(|group| {
                let walked_in_menu = menu_opening == NodeOpening::Opened
                    && group.opening(group_menus) == NodeOpening::Opened;
                let walked_on_panel =
                    group_menus.panel_items_of(group.identity()) == PanelItems::Present;
                !walked_in_menu && !walked_on_panel
            })
            .flat_map(|group| group.children())
            .map(|row| row.alerts(clock))
            .collect()
    }
}
