use iced::Subscription;
use sottomano_menus::{
    group_indicators::{
        indicator_group_content::{GroupEvent, GroupNode, IndicatorGroupContent},
        panel_node::BoxedNode,
    },
    group_menus::{group_menu_state::GroupMenuTopic, group_menu_view::TopicMenuNode},
    panel_menus::{
        agenda_menu::notification_group::pending_notifications_row::NotificationStatus,
        menu_routing::PanelMenusMessage,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        CardHeader,
        hover_card_body::{Section, hover_card_source_delivery::HoverCard},
    },
};

use crate::desktop_shell::DesktopShell;

impl DesktopShell {
    pub(crate) fn topic_group_menu_of<'shell>(
        &'shell self,
        topic: GroupMenuTopic,
        groups: impl Fn(Clock) -> Vec<BoxedNode<'shell>> + 'shell,
    ) -> TopicMenuNode<'shell> {
        TopicMenuNode::new(
            topic,
            &self.panel_contents.group_menus,
            &self.config,
            self.window_assets(),
            groups,
        )
    }

    pub(crate) fn topic_group_menu(&self, topic: GroupMenuTopic) -> TopicMenuNode<'_> {
        let groups = &self.panel_contents;
        let menu_node = self
            .topic_group_menu_of(topic, move |clock| self.topic_group_nodes(topic, clock))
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
                    let hover_card =
                        HoverCard::new(sections, Vec::new(), Vec::new(), CardHeader::Unheaded)?;
                    Some(
                        self.inspection_card(&hover_card)
                            .view(config)
                            .map(GroupEvent::Popup),
                    )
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

    fn topic_group_nodes(&self, topic: GroupMenuTopic, clock: Clock) -> Vec<BoxedNode<'_>> {
        let config = &self.config;
        let group_menus = &self.panel_contents.group_menus;
        let menus = &self.panel_contents.panel_menus;
        match topic {
            GroupMenuTopic::Gaming => {
                return menus
                    .gaming
                    .group_nodes(config, group_menus, &self.icon_catalog);
            }
            GroupMenuTopic::Display => {
                return menus
                    .display
                    .group_nodes(config, group_menus, &self.outputs);
            }
            GroupMenuTopic::Virtualization => {
                return menus.virtualization.group_nodes(config, group_menus);
            }
            GroupMenuTopic::Hardware => return menus.hardware.group_nodes(config, group_menus),
            GroupMenuTopic::Storage => return menus.storage.group_nodes(config, group_menus),
            GroupMenuTopic::Agenda => {
                return menus.agenda.group_nodes(
                    config,
                    group_menus,
                    self.notification_status(),
                    self.notifications.settings.alert_sound,
                );
            }
            GroupMenuTopic::Media => {
                return menus
                    .media
                    .group_nodes(config, group_menus, &self.desktop_entries);
            }
            GroupMenuTopic::Network => {
                return menus
                    .network
                    .group_nodes(config, group_menus, &menus.gaming.gamepad_group);
            }
            GroupMenuTopic::Applications
            | GroupMenuTopic::WindowMenuBar
            | GroupMenuTopic::SessionPower
            | GroupMenuTopic::Services
            | GroupMenuTopic::Session
            | GroupMenuTopic::Settings => {}
        }
        self.topic_group_contents(topic, clock)
            .into_iter()
            .map(|content| Box::new(GroupNode::new(content, config, group_menus)) as BoxedNode<'_>)
            .collect()
    }

    fn topic_group_contents(
        &self,
        topic: GroupMenuTopic,
        clock: Clock,
    ) -> Vec<IndicatorGroupContent<'_>> {
        let config = &self.config;
        let groups = &self.panel_contents;
        let menus = &groups.panel_menus;
        let group_menus = &groups.group_menus;
        match topic {
            GroupMenuTopic::Applications
            | GroupMenuTopic::WindowMenuBar
            | GroupMenuTopic::SessionPower
            | GroupMenuTopic::Hardware
            | GroupMenuTopic::Storage
            | GroupMenuTopic::Network
            | GroupMenuTopic::Agenda
            | GroupMenuTopic::Media
            | GroupMenuTopic::Gaming
            | GroupMenuTopic::Display
            | GroupMenuTopic::Virtualization => Vec::new(),
            GroupMenuTopic::Services => menus.services.group_contents(config, clock),
            GroupMenuTopic::Session => menus.session.group_contents(
                config,
                &self.icon_catalog,
                move |owner| self.window_placement.window_owned_by(owner).is_some(),
                clock,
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

    fn handle_sources(&self, topic: GroupMenuTopic) -> Subscription<PanelMenusMessage> {
        self.panel_contents.panel_menus.topic_subscription(
            topic,
            self.desktop_buses.connected_buses(),
            &self.config,
        )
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
