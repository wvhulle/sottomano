use corredo::{popovers::MenuRowLayout, transitions::ExpansionState};
use sottomano_bottom_start_zone::settings_menu::SettingsMenuFromParent;
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::{
    group_events::GroupEvent, indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{CardOffer, CascadeGroup},
    group_menus::{
        group_menu_settings::GroupMenuSettingsPanel,
        group_menu_state::{GroupMenuTopic, family_topic},
        group_menu_view::{MenuHandleLook, TopicMenuNode},
    },
};
use sottomano_surfaces::{
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::HoverCard, menu_key_hints::HintLetters,
    },
    menu_handles::node_key::NodeKey,
};
use sottomano_top_center_zone::agenda_menu::notification_group::pending_notifications::NotificationStatus;
use sottomano_top_end_zone::gaming_menu::menu_routing::GamingMenuFromParent;

use crate::desktop_shell::DesktopShell;

fn lifted_groups<'view, Message: Clone + 'static>(
    groups: Vec<CascadeGroup<'view, Message>>,
    lift: impl Fn(Message) -> PanelMenusMessage + Clone + 'view,
) -> Vec<CascadeGroup<'view, GroupEvent>> {
    groups
        .into_iter()
        .map(|group| {
            let lift = lift.clone();
            group.map(move |message| {
                GroupEvent::from(IndicatorGroupInteraction::PanelMenus(lift(message)))
            })
        })
        .collect()
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn notification_status(&self) -> NotificationStatus {
        NotificationStatus {
            quiet_phase: self
                .panel_contents
                .panel_menus
                .top_center
                .agenda
                .quiet_schedule_group
                .phase,
            live: self.notifications.live.len(),
            held: self.notifications.held_count(),
        }
    }

    pub(crate) fn topic_menu(&self, topic: GroupMenuTopic) -> TopicMenuNode<'_> {
        let handle_look = match topic {
            GroupMenuTopic::Gaming => self
                .panel_contents
                .panel_menus
                .top_end
                .gaming
                .handle_look(&self.icon_catalog),
            GroupMenuTopic::Hardware
            | GroupMenuTopic::Storage
            | GroupMenuTopic::Network
            | GroupMenuTopic::Agenda
            | GroupMenuTopic::Media
            | GroupMenuTopic::Home
            | GroupMenuTopic::Display
            | GroupMenuTopic::Virtualization
            | GroupMenuTopic::Services
            | GroupMenuTopic::Session
            | GroupMenuTopic::Settings
            | GroupMenuTopic::Applications
            | GroupMenuTopic::WindowMenuBar
            | GroupMenuTopic::SessionPower => MenuHandleLook::default(),
        };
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

    pub(crate) fn settings_input(&self) -> SettingsMenuFromParent<'_> {
        let contents = &self.panel_contents;
        SettingsMenuFromParent {
            scheme: contents
                .panel_menus
                .top_end
                .display
                .dark_mode_group
                .scheme(),
            menu_overrides: contents.group_menus.appearance_group.layer.overrides,
            workspace_switcher: &self.workspace_switcher,
            window_list: &contents.output_windows.window_list,
            toast_arrangement: self.notifications.settings.toast_arrangement,
        }
    }

    pub(crate) fn topic_cascade_groups(
        &self,
        topic: GroupMenuTopic,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'_, GroupEvent>> {
        let contents = &self.panel_contents;
        let menus = &contents.panel_menus;
        let config = &self.config;
        let clock = self.clock;
        match topic {
            GroupMenuTopic::Hardware => lifted_groups(
                menus
                    .top_start
                    .hardware
                    .cascade_groups(config, clock, layout, open_submenus),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::Storage => lifted_groups(
                menus
                    .top_start
                    .storage
                    .cascade_groups(config, clock, layout, open_submenus),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::Network => lifted_groups(
                menus.top_start.network.cascade_groups(
                    config,
                    clock,
                    layout,
                    &menus.top_end.gaming.gamepad_group.gamepad_state.controllers,
                    open_submenus,
                ),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::Agenda => lifted_groups(
                menus.top_center.agenda.cascade_groups(
                    &menus.location,
                    config,
                    clock,
                    layout,
                    self.notification_status(),
                    self.notifications.settings.alert_sound,
                    open_submenus,
                ),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::Media => lifted_groups(
                menus.top_end.media.cascade_groups(
                    config,
                    clock,
                    &self.desktop_entries,
                    layout,
                    open_submenus,
                ),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::Gaming => lifted_groups(
                menus.top_end.gaming.cascade_groups(
                    config,
                    clock,
                    layout,
                    GamingMenuFromParent {
                        icon_catalog: &self.icon_catalog,
                    },
                    open_submenus,
                ),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::Home => lifted_groups(
                menus
                    .top_end
                    .home
                    .cascade_groups(config, clock, layout, open_submenus),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::Display => lifted_groups(
                menus.top_end.display.cascade_groups(
                    config,
                    clock,
                    &self.outputs,
                    layout,
                    open_submenus,
                ),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::Virtualization => lifted_groups(
                menus.bottom_end.virtualization.cascade_groups(
                    config,
                    clock,
                    layout,
                    open_submenus,
                ),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::Services => lifted_groups(
                menus
                    .bottom_end
                    .services
                    .cascade_groups(config, clock, layout, open_submenus),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::Session => lifted_groups(
                menus.bottom_end.session.cascade_groups(
                    config,
                    clock,
                    layout,
                    &self.icon_catalog,
                    &self.window_placement,
                    open_submenus,
                ),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::Settings => lifted_groups(
                menus.bottom_start.settings.cascade_groups(
                    config,
                    clock,
                    layout,
                    self.settings_input(),
                    open_submenus,
                ),
                PanelMenusMessage::from,
            )
            .into_iter()
            .chain(
                GroupMenuSettingsPanel {
                    node_states: &contents.group_menus,
                }
                .cascade_groups(config, clock, layout, open_submenus)
                .map(|cascade_group| {
                    cascade_group.map(|message| {
                        GroupEvent::from(IndicatorGroupInteraction::GroupMenus(message))
                    })
                }),
            )
            .chain([contents
                .window_menu_bar
                .switch_cascade_group(config, clock, layout, open_submenus)
                .map(|interaction| {
                    GroupEvent::from(IndicatorGroupInteraction::WindowMenuBar(interaction))
                })])
            .collect(),
            GroupMenuTopic::SessionPower => lifted_groups(
                menus.top_end.session_power.cascade_groups(
                    config,
                    clock,
                    layout,
                    menus
                        .bottom_end
                        .session
                        .idle_pause_groups
                        .chain_state
                        .idle_chain(),
                    open_submenus,
                ),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::Applications => lifted_groups(
                menus.bottom_start.applications.cascade_groups(
                    config,
                    clock,
                    layout,
                    menus.bottom_start.applications_input(&self.icon_catalog),
                    self.menu_output(),
                    open_submenus,
                ),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::WindowMenuBar => Vec::new(),
        }
    }

    pub(crate) fn row_card(&self, key: &IndicatorKey) -> Option<HoverCard> {
        let contents = &self.panel_contents;
        let menus = &contents.panel_menus;
        let config = &self.config;
        let clock = self.clock;
        match family_topic(key.group.family) {
            GroupMenuTopic::Hardware => menus.top_start.hardware.card(key, config, clock).into(),
            GroupMenuTopic::Storage => menus.top_start.storage.card(key, config, clock),
            GroupMenuTopic::Network => menus.top_start.network.card(
                key,
                config,
                clock,
                &menus.top_end.gaming.gamepad_group.gamepad_state.controllers,
            ),
            GroupMenuTopic::Agenda => menus.top_center.agenda.card(
                &menus.location,
                key,
                config,
                clock,
                self.notification_status(),
                self.notifications.settings.alert_sound,
            ),
            GroupMenuTopic::Media => {
                menus
                    .top_end
                    .media
                    .card(key, config, clock, &self.desktop_entries)
            }
            GroupMenuTopic::Gaming => {
                menus
                    .top_end
                    .gaming
                    .card(key, &self.icon_catalog, config, clock)
            }
            GroupMenuTopic::Home => menus.top_end.home.card(key, config, clock),
            GroupMenuTopic::Display => {
                menus
                    .top_end
                    .display
                    .card(key, config, clock, &self.outputs)
            }
            GroupMenuTopic::Virtualization => {
                menus.bottom_end.virtualization.card(key, config, clock)
            }
            GroupMenuTopic::Services => menus.bottom_end.services.card(key, config, clock),
            GroupMenuTopic::Session => menus.bottom_end.session.card(
                key,
                config,
                clock,
                &self.icon_catalog,
                &self.window_placement,
            ),
            GroupMenuTopic::Settings => match contents.group_menus.card(key, config, clock) {
                CardOffer::Card(hover_card) => Some(hover_card),
                CardOffer::NoCard => {
                    menus
                        .bottom_start
                        .settings
                        .card(key, config, clock, self.settings_input())
                }
            },
            GroupMenuTopic::SessionPower => menus.top_end.session_power.card(
                key,
                config,
                clock,
                menus
                    .bottom_end
                    .session
                    .idle_pause_groups
                    .chain_state
                    .idle_chain(),
            ),
            GroupMenuTopic::Applications => menus.bottom_start.applications.card(
                key,
                menus.bottom_start.applications_input(&self.icon_catalog),
                config,
                clock,
            ),
            GroupMenuTopic::WindowMenuBar => None,
        }
    }
}
