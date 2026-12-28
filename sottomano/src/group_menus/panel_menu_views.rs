use corredo::{popovers::MenuRowLayout, transitions::ExpansionState};
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::{
    group_events::GroupEvent, indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::ShellReadings,
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{CardOffer, CascadeGroup, NodeTarget},
    group_menus::{
        group_menu_settings::GroupMenuSettingsPanel, group_menu_state::GroupMenuTopic,
        group_menu_view::TopicMenuNode,
    },
};
use sottomano_surfaces::{
    hover_cards::menu_key_hints::HintLetters, menu_handles::node_key::NodeKey,
    node_paths::group_paths::GroupPath,
};
use sottomano_top_center_zone::agenda_menu::notification_group::pending_notifications::NotificationStatus;

use crate::desktop_shell::DesktopShell;

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn notification_status(&self) -> NotificationStatus {
        NotificationStatus {
            alert_sound: self.notifications.settings.alert_sound,
            live: self.notifications.live.len(),
            held: self.notifications.held_count(),
        }
    }

    pub(crate) fn shell_readings(&self) -> ShellReadings<'_> {
        ShellReadings {
            desktop_entries: &self.desktop_entries,
            icon_catalog: &self.icon_catalog,
            outputs: &self.outputs,
            window_placement: &self.window_placement,
            notification_status: self.notification_status(),
            menu_overrides: self
                .panel_contents
                .group_menus
                .appearance_group
                .layer
                .overrides,
            workspace_switcher: &self.workspace_switcher,
            window_list: &self.panel_contents.output_windows.window_list,
            toast_arrangement: self.notifications.settings.toast_arrangement,
            menu_output: self.hover_card.menu_output(),
        }
    }

    pub(crate) fn topic_menu(&self, topic: GroupMenuTopic) -> TopicMenuNode<'_> {
        let handle_look = self.panel_contents.panel_menus.handle_look(
            topic.into(),
            self.shell_readings(),
            self.clock,
        );
        TopicMenuNode {
            topic,
            group_menus: &self.panel_contents.group_menus,
            config: &self.config,
            assets: self.window_assets(),
            handle_look,
            alert_lines: self.panel_alerts.row_lines.topic_lines(topic),
            handle_expansion: ExpansionState::Collapsed,
            hint_letters: HintLetters::Hidden,
        }
    }

    pub(crate) fn topic_cascade_groups(
        &self,
        topic: GroupMenuTopic,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'_, GroupEvent>> {
        let contents = &self.panel_contents;
        let config = &self.config;
        let clock = self.clock;
        let menu_groups = contents
            .panel_menus
            .cascade_groups(
                topic.into(),
                self.shell_readings(),
                config,
                clock,
                layout,
                open_submenus,
            )
            .into_iter()
            .map(|cascade_group| {
                cascade_group
                    .map(|message| GroupEvent::from(IndicatorGroupInteraction::PanelMenus(message)))
            });
        if topic != GroupMenuTopic::Settings {
            return menu_groups.collect();
        }
        let menu_settings = GroupMenuSettingsPanel {
            node_states: &contents.group_menus,
        }
        .cascade_groups(config, clock, layout, open_submenus)
        .map(|cascade_group| {
            cascade_group
                .map(|message| GroupEvent::from(IndicatorGroupInteraction::GroupMenus(message)))
        });
        let menu_bar_switch = contents
            .window_menu_bar
            .switch_cascade_group(config, clock, layout, open_submenus)
            .map(|interaction| {
                GroupEvent::from(IndicatorGroupInteraction::WindowMenuBar(interaction))
            });
        menu_groups
            .chain(menu_settings)
            .chain([menu_bar_switch])
            .collect()
    }

    pub(crate) fn node_card(&self, card_target: &NodeTarget) -> CardOffer {
        let contents = &self.panel_contents;
        match contents
            .group_menus
            .card(card_target, &self.config, self.clock)
        {
            CardOffer::NoCard => contents.panel_menus.card(
                GroupMenuTopic::from(&GroupPath::from(card_target)).into(),
                card_target,
                self.shell_readings(),
                &self.config,
                self.clock,
            ),
            settings_card @ CardOffer::Card(_) => settings_card,
        }
    }
}
