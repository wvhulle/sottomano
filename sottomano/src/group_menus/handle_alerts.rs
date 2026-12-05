use sottomano_menus::{
    group_indicators::{
        indicator_group_content::IndicatorGroupContent,
        panel_node::{NodeAlerts, NodeKey, NodeOpening, PanelNode},
    },
    group_menus::group_menu_state::{GroupMenuTopic, PanelItems},
};
use sottomano_surfaces::background_runtime::clock::Clock;

use crate::desktop_shell::DesktopShell;

impl DesktopShell {
    pub(crate) fn coarse_alert_contents(
        &self,
        topic: GroupMenuTopic,
    ) -> Vec<IndicatorGroupContent<'_>> {
        let config = &self.config;
        let menus = &self.panel_contents.panel_menus;
        match topic {
            GroupMenuTopic::Hardware => menus.hardware.coarse_alert_contents(config, self.clock),
            GroupMenuTopic::Storage => menus.storage.coarse_alert_contents(config),
            GroupMenuTopic::Services => menus.services.coarse_alert_contents(config, self.clock),
            GroupMenuTopic::Agenda => menus.agenda.coarse_alert_contents(config, self.clock),
            GroupMenuTopic::Network => menus.network.coarse_alert_contents(),
            GroupMenuTopic::Gaming => menus.gaming.coarse_alert_contents(config, self.clock),
            GroupMenuTopic::Media
            | GroupMenuTopic::Display
            | GroupMenuTopic::Virtualization
            | GroupMenuTopic::Session
            | GroupMenuTopic::Settings
            | GroupMenuTopic::Applications
            | GroupMenuTopic::WindowMenuBar
            | GroupMenuTopic::SessionPower => Vec::new(),
        }
    }

    pub(crate) fn handle_alerts(&self, topic: GroupMenuTopic, clock: Clock) -> NodeAlerts {
        let group_menus = &self.panel_contents.group_menus;
        let menu_opening = group_menus.opening(&NodeKey::Menu(topic));
        self.topic_group_menu_of(topic, move || self.coarse_alert_contents(topic))
            .children()
            .into_iter()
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
