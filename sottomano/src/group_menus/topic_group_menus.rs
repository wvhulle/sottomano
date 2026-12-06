use iced::Subscription;
use sottomano_menus::{
    group_indicators::{group_events::GroupEvent, panel_node::ErasedNode},
    group_menus::{group_menu_state::GroupMenuTopic, group_menu_view::TopicMenuNode},
    panel_menus::{
        agenda_menu::notification_group::pending_notifications::NotificationStatus,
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
        groups: impl Fn(Clock) -> Vec<ErasedNode<'shell>> + 'shell,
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

    fn topic_group_nodes(&self, topic: GroupMenuTopic, clock: Clock) -> Vec<ErasedNode<'_>> {
        let groups = &self.panel_contents;
        let menus = &groups.panel_menus;
        match topic {
            GroupMenuTopic::Hardware => menus.hardware.group_nodes(),
            GroupMenuTopic::Storage => menus.storage.group_nodes(),
            GroupMenuTopic::Network => menus.network.group_nodes(&menus.gaming.gamepad_group),
            GroupMenuTopic::Agenda => menus.agenda.group_nodes(
                self.notification_status(),
                self.notifications.settings.alert_sound,
            ),
            GroupMenuTopic::Media => menus.media.group_nodes(&self.desktop_entries, clock),
            GroupMenuTopic::Gaming => menus.gaming.group_nodes(&self.config, &self.icon_catalog),
            GroupMenuTopic::Display => menus.display.group_nodes(&self.outputs),
            GroupMenuTopic::Virtualization => menus.virtualization.group_nodes(),
            GroupMenuTopic::Services => menus.services.group_nodes(),
            GroupMenuTopic::Session => {
                menus.session.group_nodes(&self.icon_catalog, move |owner| {
                    self.window_placement.window_owned_by(owner).is_some()
                })
            }
            GroupMenuTopic::Settings => menus
                .settings
                .surface_settings_nodes(
                    menus.shell_appearance(groups.group_menus.layer.appearance()),
                    &self.workspace_switcher,
                    &groups.output_windows.window_list,
                    self.notifications.settings.toast_arrangement,
                )
                .into_iter()
                .chain(menus.settings.menu_settings_nodes(
                    &groups.group_menus,
                    &groups.window_menu_bar,
                    &groups.app_launcher_menu,
                ))
                .collect(),
            GroupMenuTopic::Applications
            | GroupMenuTopic::WindowMenuBar
            | GroupMenuTopic::SessionPower => Vec::new(),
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
