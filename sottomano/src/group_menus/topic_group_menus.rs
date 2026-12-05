use iced::Subscription;
use sottomano_menus::{
    group_indicators::indicator_group_content::{GroupEvent, IndicatorGroupContent},
    group_menus::{
        group_menu_state::GroupMenuTopic, group_menu_view::TopicMenuNode,
        group_source_demand::GroupSourceDemand, panel_root_node::PanelRootNode,
    },
    panel_menus::{
        agenda_menu::notification_group::pending_notifications_indicator::NotificationStatus,
        menu_routing::PanelMenusMessage,
    },
};
use sottomano_surfaces::{
    hover_cards::hover_card_body::Section, indicator_group_identity::IndicatorGroupFamily,
};

use crate::{
    desktop_panels::composed_menu_topics, desktop_shell::DesktopShell,
    group_menus::handle_alerts::handle_alert_families,
};

impl DesktopShell {
    pub(crate) fn panel_root_node(&self) -> PanelRootNode<'_> {
        PanelRootNode::new(move || {
            composed_menu_topics()
                .map(|topic| self.topic_group_menu(topic))
                .collect()
        })
    }

    pub(crate) fn topic_group_menu_of<'shell>(
        &'shell self,
        topic: GroupMenuTopic,
        groups: impl Fn() -> Vec<IndicatorGroupContent<'shell>> + 'shell,
    ) -> TopicMenuNode<'shell> {
        TopicMenuNode::new(
            topic,
            &self.panel_contents.group_menus,
            &self.config,
            self.window_assets(),
            self.menu_appearance().side_cards,
            groups,
        )
    }

    pub(crate) fn topic_group_menu(&self, topic: GroupMenuTopic) -> TopicMenuNode<'_> {
        let groups = &self.panel_contents;
        let menu_node = self
            .topic_group_menu_of(topic, move || {
                self.topic_group_contents(topic)
                    .into_iter()
                    .map(|content| {
                        let family = content.family();
                        content.with_demand_sources(move |demand| {
                            self.topic_sources(topic, |shown_family| {
                                if shown_family == family {
                                    demand
                                } else {
                                    GroupSourceDemand::hidden()
                                }
                            })
                        })
                    })
                    .collect()
            })
            .with_handle_alerts(move |clock| self.handle_alerts(topic, clock))
            .with_handle_sources(move || self.handle_sources(topic));
        let config = &self.config;
        let icon_catalog = &self.icon_catalog;
        match topic {
            GroupMenuTopic::Gaming => {
                menu_node.with_handle_badge(groups.panel_menus.gaming.handle_badge(icon_catalog))
            }
            GroupMenuTopic::WindowMenuBar => menu_node.with_cascade_entries(move |direction| {
                groups
                    .window_menu_bar
                    .menu_entries(config, icon_catalog, direction)
            }),
            GroupMenuTopic::Applications => menu_node.with_cascade_entries(move |direction| {
                let app_card_view = |sections: Vec<Section>| {
                    self.inspection_card(&sections)
                        .view(config)
                        .map(|card| card.map(GroupEvent::Popup))
                };
                groups.app_launcher_menu.menu_entries(
                    icon_catalog,
                    config,
                    self.menu_output(),
                    &app_card_view,
                    direction,
                )
            }),
            GroupMenuTopic::SessionPower => menu_node.with_cascade_entries(move |direction| {
                groups
                    .panel_menus
                    .session_power
                    .session_power_group
                    .menu_entries(
                        config,
                        groups.panel_menus.session.idle_pause_groups.idle_chain(),
                        direction,
                    )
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
            | GroupMenuTopic::Settings => menu_node,
        }
    }

    fn topic_group_contents(&self, topic: GroupMenuTopic) -> Vec<IndicatorGroupContent<'_>> {
        let config = &self.config;
        let groups = &self.panel_contents;
        let menus = &groups.panel_menus;
        let group_menus = &groups.group_menus;
        match topic {
            GroupMenuTopic::Applications
            | GroupMenuTopic::WindowMenuBar
            | GroupMenuTopic::SessionPower => Vec::new(),
            GroupMenuTopic::Hardware => menus.hardware.group_contents(config, self.clock),
            GroupMenuTopic::Storage => menus.storage.group_contents(config),
            GroupMenuTopic::Network => menus
                .network
                .group_contents(&menus.gaming.gamepad_group, self.clock),
            GroupMenuTopic::Agenda => menus.agenda.group_contents(
                config,
                self.notification_status(),
                self.notifications.settings.alert_sound,
                self.clock,
            ),
            GroupMenuTopic::Media => {
                menus
                    .media
                    .group_contents(config, &self.desktop_entries, self.clock)
            }
            GroupMenuTopic::Gaming => {
                menus
                    .gaming
                    .group_contents(config, &self.icon_catalog, self.clock)
            }
            GroupMenuTopic::Display => {
                menus
                    .display
                    .group_contents(config, &self.outputs, self.clock)
            }
            GroupMenuTopic::Virtualization => menus.virtualization.group_contents(config),
            GroupMenuTopic::Services => menus.services.group_contents(config, self.clock),
            GroupMenuTopic::Session => menus.session.group_contents(
                config,
                &self.icon_catalog,
                move |owner| self.window_placement.window_owned_by(owner).is_some(),
                self.clock,
            ),
            GroupMenuTopic::Settings => menus
                .settings
                .surface_settings_contents(
                    config,
                    menus.shell_appearance(group_menus.layer.appearance()),
                    &self.workspace_switcher,
                    &groups.output_windows.window_list,
                    self.notifications.settings.toast_arrangement,
                )
                .into_iter()
                .chain(menus.settings.menu_settings_contents(
                    config,
                    group_menus,
                    &groups.window_menu_bar,
                    &groups.app_launcher_menu,
                ))
                .collect(),
        }
    }

    fn topic_sources(
        &self,
        topic: GroupMenuTopic,
        source_demand: impl Fn(IndicatorGroupFamily) -> GroupSourceDemand,
    ) -> Subscription<PanelMenusMessage> {
        self.panel_contents.panel_menus.topic_subscription(
            topic,
            self.desktop_buses.connected_buses(),
            &self.config,
            source_demand,
        )
    }

    fn handle_sources(&self, topic: GroupMenuTopic) -> Subscription<PanelMenusMessage> {
        let families = handle_alert_families(topic);
        self.topic_sources(topic, |family| {
            if families.contains(&family) {
                GroupSourceDemand::all_rows()
            } else {
                GroupSourceDemand::hidden()
            }
        })
    }

    pub(crate) fn notification_status(&self) -> NotificationStatus {
        NotificationStatus {
            quiet_phase: self
                .panel_contents
                .panel_menus
                .agenda
                .quiet_schedule_group
                .phase,
            live: self.notifications.live.len(),
            held: self.notifications.held_count(),
        }
    }
}
