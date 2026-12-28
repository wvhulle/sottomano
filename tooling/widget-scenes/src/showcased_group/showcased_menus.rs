use std::{collections::HashMap, path::Path};

use corredo::popovers::MenuRowLayout;
use iced::{Element, Task, widget::Row};
use sottomano_bottom_end_zone::{BottomEndMessage, session_menu::SessionParentState};
use sottomano_bottom_start_zone::{BottomStartMessage, settings_menu::SettingsParentState};
use sottomano_compositor_model::{
    compositor_backend::CompositorBackend, compositor_output_facts::OutputInfo,
    compositor_styling_model::CompositorStylingFacts,
    compositor_window_state::CompositorWindowState,
};
use sottomano_compositors::compositor_connection::{
    CompositorBackendConsumer, consumed_compiled_in_compositor,
};
use sottomano_panel_menus::{
    group_events::GroupEvent,
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::{PanelMenus, ShellReadings, menu_routing::PanelMenusMessage},
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        CardOffer, CascadeGroup, DrawPlacement, MenuFocus, NodeAction, NodeStateChange,
        NodeStateMessage, NodeTarget, PanelNode,
    },
    group_menus::{
        group_menu_settings::GroupMenuSettingsPanel,
        group_menu_state::{GroupMenuMessage, GroupMenuTopic, NodeStates, family_topic},
    },
    menu_update::ShellRequest,
};
use sottomano_shell_themes::theme_overrides::LayerOverrides;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, PopupMessage, hover_card_body::shown_hover_card::HoverCard},
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    menu_handles::node_key::NodeKey,
    notification_toasts::toast_preferences::{AlertSound, ToastArrangement},
    window_list::workspace_window_rows::WindowList,
    workspace_switcher::switcher_state::WorkspaceSwitcher,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_system_readings::desktop_windows_apps::{
    desktop_entries::DesktopEntries, window_edge_placement::Placement,
};
use sottomano_toml_config::{Config, SecretPaths, screen_edges::Position};
use sottomano_top_center_zone::{
    TopCenterMessage,
    agenda_menu::{
        AgendaParentState, notification_group::pending_notifications::NotificationStatus,
    },
};
use sottomano_top_end_zone::TopEndMessage;
use sottomano_top_start_zone::TopStartMessage;

use crate::{
    showcase_message::{ShowcaseInteraction, ShowcaseMessage},
    showcased_group::SHOWCASE_OUTPUT,
};

const UNREAD_CONFIG_HOME: &str = "showcase-never-reads-this";

pub struct MenuSeed {
    pub topic: GroupMenuTopic,
    pub position: Position,
    pub families: Vec<IndicatorGroupFamily>,
    pub messages: Vec<PanelMenusMessage>,
}

impl MenuSeed {
    #[must_use]
    pub fn merged(seeds: impl IntoIterator<Item = MenuSeed>) -> MenuSeed {
        seeds
            .into_iter()
            .reduce(|mut merged, seed| {
                merged.families.extend(seed.families);
                merged.messages.extend(seed.messages);
                merged
            })
            .expect("a merged menu seed holds at least one seed")
    }
}

pub struct ShowcasedMenus {
    pub menus: PanelMenus,
    pub topic: GroupMenuTopic,
    pub position: Position,
    pub families: Vec<IndicatorGroupFamily>,
    pub icon_catalog: IconCatalog,
    pub desktop_entries: DesktopEntries,
    pub window_list: WindowList,
    pub workspace_switcher: WorkspaceSwitcher,
    pub outputs: HashMap<String, OutputInfo>,
    pub window_placement: Placement,
}

fn lifted(message: PanelMenusMessage) -> GroupEvent {
    GroupEvent::Interaction(IndicatorGroupInteraction::PanelMenus(message))
}

fn lifted_groups<'view, Message: Clone + 'static>(
    groups: Vec<CascadeGroup<'view, Message>>,
    lift: impl Fn(Message) -> PanelMenusMessage + Clone + 'view,
) -> Vec<CascadeGroup<'view, GroupEvent>> {
    groups
        .into_iter()
        .map(|group| {
            let lift = lift.clone();
            group.map(move |message| lifted(lift(message)))
        })
        .collect()
}

pub fn node_action_task(action: NodeAction<PanelMenusMessage>) -> Task<ShowcaseMessage> {
    match action {
        NodeAction::Batch(actions) => Task::batch(actions.into_iter().map(node_action_task)),
        NodeAction::Shell(ShellRequest::ChooseShellTheme(theme)) => {
            Task::done(ShowcaseMessage::ShellThemeChosen(theme))
        }
        NodeAction::Shell(ShellRequest::InspectRow(indicator)) => {
            Task::done(ShowcaseMessage::NodeStates(GroupMenuMessage::InspectRow {
                menu: family_topic(indicator.group.family),
                indicator,
            }))
        }
        NodeAction::Shell(ShellRequest::HoverCard(hover)) => {
            Task::done(ShowcaseMessage::Interaction(ShowcaseInteraction::Popup(
                PopupMessage::HoverCard(hover),
            )))
        }
        NodeAction::None
        | NodeAction::Run(_)
        | NodeAction::Alerts(_)
        | NodeAction::Raised(_)
        | NodeAction::Notify(_)
        | NodeAction::NotifyWithActions(_)
        | NodeAction::Shell(_) => Task::none(),
    }
}

impl ShowcasedMenus {
    pub fn pin_groups(
        &mut self,
        pinned_groups: Vec<IndicatorGroupKey>,
        config: &Config,
        clock: Clock,
    ) {
        let _armed_timers = self.menus.update(
            PanelMenusMessage::Shared(NodeStateMessage::Focus(MenuFocus::Closed)),
            ShellReadings {
                desktop_entries: &self.desktop_entries,
                icon_catalog: &self.icon_catalog,
                outputs: &self.outputs,
                window_placement: &self.window_placement,
                notification_status: ShowcasedMenus::notification_status(),
                menu_overrides: LayerOverrides::default(),
                workspace_switcher: &self.workspace_switcher,
                window_list: &self.window_list,
                toast_arrangement: ToastArrangement::BesideSender,
            },
            config,
            clock,
        );
        pinned_groups.into_iter().for_each(|pinned_group| {
            let _unsaved_pin = self.menus.update(
                PanelMenusMessage::Shared(NodeStateMessage::Addressed(
                    NodeTarget::Group(pinned_group),
                    NodeStateChange::TogglePin,
                )),
                ShellReadings {
                    desktop_entries: &self.desktop_entries,
                    icon_catalog: &self.icon_catalog,
                    outputs: &self.outputs,
                    window_placement: &self.window_placement,
                    notification_status: ShowcasedMenus::notification_status(),
                    menu_overrides: LayerOverrides::default(),
                    workspace_switcher: &self.workspace_switcher,
                    window_list: &self.window_list,
                    toast_arrangement: ToastArrangement::BesideSender,
                },
                config,
                clock,
            );
        });
    }

    #[must_use]
    pub fn seeded(seed: MenuSeed, config: &Config, clock: Clock) -> Self {
        let showcased_facts = consumed_compiled_in_compositor("niri", StylingFactsOfBackend)
            .expect("widget scenes build with the niri compositor feature");
        let compositor_rules =
            CompositorRulesFile::new(Path::new(UNREAD_CONFIG_HOME), showcased_facts);
        let desktop_entries = DesktopEntries::default();
        let icon_catalog = IconCatalog::default();
        let outputs = HashMap::new();
        let window_list = WindowList::default();
        let workspace_switcher = WorkspaceSwitcher::default();
        let window_placement = Placement::derive(&CompositorWindowState::default());
        let mut menus = PanelMenus::new(config, SecretPaths::default(), compositor_rules, clock);
        seed.messages.into_iter().for_each(|message| {
            let _fixture_action = menus.update(
                message,
                ShellReadings {
                    desktop_entries: &desktop_entries,
                    icon_catalog: &icon_catalog,
                    outputs: &outputs,
                    window_placement: &window_placement,
                    notification_status: ShowcasedMenus::notification_status(),
                    menu_overrides: LayerOverrides::default(),
                    workspace_switcher: &workspace_switcher,
                    window_list: &window_list,
                    toast_arrangement: ToastArrangement::BesideSender,
                },
                config,
                clock,
            );
        });
        ShowcasedMenus {
            menus,
            topic: seed.topic,
            position: seed.position,
            families: seed.families,
            icon_catalog,
            desktop_entries,
            window_list,
            workspace_switcher,
            outputs,
            window_placement,
        }
    }

    pub fn update(
        &mut self,
        message: PanelMenusMessage,
        config: &Config,
        clock: Clock,
    ) -> Task<ShowcaseMessage> {
        node_action_task(self.menus.update(
            message,
            ShellReadings {
                desktop_entries: &self.desktop_entries,
                icon_catalog: &self.icon_catalog,
                outputs: &self.outputs,
                window_placement: &self.window_placement,
                notification_status: ShowcasedMenus::notification_status(),
                menu_overrides: LayerOverrides::default(),
                workspace_switcher: &self.workspace_switcher,
                window_list: &self.window_list,
                toast_arrangement: ToastArrangement::BesideSender,
            },
            config,
            clock,
        ))
    }

    pub fn notification_status() -> NotificationStatus {
        NotificationStatus {
            alert_sound: AlertSound::Silent,
            live: 0,
            held: 0,
        }
    }

    fn settings_state<'view>(
        &'view self,
        group_menus: &'view NodeStates,
    ) -> SettingsParentState<'view> {
        SettingsParentState {
            scheme: self.menus.top_end.display.dark_mode.scheme(),
            menu_overrides: group_menus.appearance_group.layer.overrides,
            workspace_switcher: &self.workspace_switcher,
            window_list: &self.window_list,
            toast_arrangement: ToastArrangement::BesideSender,
        }
    }

    #[must_use]
    pub fn panel_items<'view>(
        &'view self,
        config: &'view Config,
        group_menus: &'view NodeStates,
        clock: Clock,
    ) -> Element<'view, GroupEvent> {
        let menus = &self.menus;
        let place = DrawPlacement::PanelItem;
        match self.topic {
            GroupMenuTopic::Hardware => menus
                .top_start
                .hardware
                .view(config, clock, place, (), ())
                .map(|message| {
                    lifted(PanelMenusMessage::TopStart(TopStartMessage::Hardware(
                        message,
                    )))
                }),
            GroupMenuTopic::Storage => menus
                .top_start
                .storage
                .view(config, clock, place, (), ())
                .map(|message| {
                    lifted(PanelMenusMessage::TopStart(TopStartMessage::Storage(
                        message,
                    )))
                }),
            GroupMenuTopic::Network => menus
                .top_start
                .network
                .view(
                    config,
                    clock,
                    place,
                    (),
                    &menus.top_end.gaming.readings.gamepad_state.controllers,
                )
                .map(|message| {
                    lifted(PanelMenusMessage::TopStart(TopStartMessage::Network(
                        message,
                    )))
                }),
            GroupMenuTopic::Agenda => menus
                .top_center
                .agenda
                .view(
                    config,
                    clock,
                    place,
                    (),
                    AgendaParentState {
                        location: &menus.location,
                        notification_status: Self::notification_status(),
                        clock,
                    },
                )
                .map(|message| {
                    lifted(PanelMenusMessage::TopCenter(TopCenterMessage::Agenda(
                        message,
                    )))
                }),
            GroupMenuTopic::Media => menus
                .top_end
                .media
                .view(config, clock, place, (), &self.desktop_entries)
                .map(|message| lifted(PanelMenusMessage::TopEnd(TopEndMessage::Media(message)))),
            GroupMenuTopic::Gaming => menus
                .top_end
                .gaming
                .view(config, clock, place, (), &self.icon_catalog)
                .map(|message| lifted(PanelMenusMessage::TopEnd(TopEndMessage::Gaming(message)))),
            GroupMenuTopic::Home => menus
                .top_end
                .home
                .view(config, clock, place, (), ())
                .map(|message| lifted(PanelMenusMessage::TopEnd(TopEndMessage::Home(message)))),
            GroupMenuTopic::Display => menus
                .top_end
                .display
                .view(config, clock, place, (), &self.outputs)
                .map(|message| lifted(PanelMenusMessage::TopEnd(TopEndMessage::Display(message)))),
            GroupMenuTopic::Virtualization => menus
                .bottom_end
                .virtualization
                .view(config, clock, place, (), ())
                .map(|message| {
                    lifted(PanelMenusMessage::BottomEnd(
                        BottomEndMessage::Virtualization(message),
                    ))
                }),
            GroupMenuTopic::Services => menus
                .bottom_end
                .services
                .view(config, clock, place, (), ())
                .map(|message| {
                    lifted(PanelMenusMessage::BottomEnd(BottomEndMessage::Services(
                        message,
                    )))
                }),
            GroupMenuTopic::Session => menus
                .bottom_end
                .session
                .view(
                    config,
                    clock,
                    place,
                    (),
                    SessionParentState {
                        icon_catalog: &self.icon_catalog,
                        window_placement: &self.window_placement,
                    },
                )
                .map(|message| {
                    lifted(PanelMenusMessage::BottomEnd(BottomEndMessage::Session(
                        message,
                    )))
                }),
            GroupMenuTopic::Settings => menus
                .bottom_start
                .settings
                .view(config, clock, place, (), self.settings_state(group_menus))
                .map(|message| {
                    lifted(PanelMenusMessage::BottomStart(
                        BottomStartMessage::Settings(message),
                    ))
                }),
            GroupMenuTopic::SessionPower => menus
                .top_end
                .session_power
                .view(
                    config,
                    clock,
                    place,
                    (),
                    menus
                        .bottom_end
                        .session
                        .idle_control
                        .chain_state
                        .idle_chain(),
                )
                .map(|message| {
                    lifted(PanelMenusMessage::TopEnd(TopEndMessage::SessionPower(
                        message,
                    )))
                }),
            GroupMenuTopic::Applications => menus
                .bottom_start
                .applications
                .view(
                    config,
                    clock,
                    place,
                    (),
                    menus.bottom_start.applications_input(&self.icon_catalog),
                )
                .map(|message| lifted(PanelMenusMessage::from(message))),
            GroupMenuTopic::WindowMenuBar => Row::new().into(),
        }
    }

    #[must_use]
    pub fn cascade_groups<'view>(
        &'view self,
        config: &'view Config,
        group_menus: &'view NodeStates,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'view, GroupEvent>> {
        let menus = &self.menus;
        let groups = match self.topic {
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
                    &menus.top_end.gaming.readings.gamepad_state.controllers,
                    open_submenus,
                ),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::Agenda => lifted_groups(
                menus.top_center.agenda.cascade_groups(
                    config,
                    clock,
                    layout,
                    AgendaParentState {
                        location: &menus.location,
                        notification_status: Self::notification_status(),
                        clock,
                    },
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
                    &self.icon_catalog,
                    layout,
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
                    SessionParentState {
                        icon_catalog: &self.icon_catalog,
                        window_placement: &self.window_placement,
                    },
                    open_submenus,
                ),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::Settings => lifted_groups(
                menus.bottom_start.settings.cascade_groups(
                    config,
                    clock,
                    layout,
                    self.settings_state(group_menus),
                    open_submenus,
                ),
                PanelMenusMessage::from,
            )
            .into_iter()
            .chain(
                GroupMenuSettingsPanel {
                    node_states: group_menus,
                }
                .cascade_groups(config, clock, layout, open_submenus)
                .map(|cascade_group| {
                    cascade_group.map(|message| {
                        GroupEvent::Interaction(IndicatorGroupInteraction::GroupMenus(message))
                    })
                }),
            )
            .collect(),
            GroupMenuTopic::SessionPower => lifted_groups(
                menus.top_end.session_power.cascade_groups(
                    config,
                    clock,
                    layout,
                    menus
                        .bottom_end
                        .session
                        .idle_control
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
                    SHOWCASE_OUTPUT,
                    open_submenus,
                ),
                PanelMenusMessage::from,
            ),
            GroupMenuTopic::WindowMenuBar => Vec::new(),
        };
        groups
            .into_iter()
            .filter(|group| self.families.contains(&group.key.family))
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        group_menus: &NodeStates,
        clock: Clock,
    ) -> Option<HoverCard> {
        let menus = &self.menus;
        match family_topic(key.group.family) {
            GroupMenuTopic::Hardware => menus.top_start.hardware.card(key, config, clock).into(),
            GroupMenuTopic::Storage => menus.top_start.storage.card(key, config, clock),
            GroupMenuTopic::Network => menus.top_start.network.card(
                key,
                config,
                clock,
                &menus.top_end.gaming.readings.gamepad_state.controllers,
            ),
            GroupMenuTopic::Agenda => menus.top_center.agenda.card(
                key,
                config,
                clock,
                AgendaParentState {
                    location: &menus.location,
                    notification_status: Self::notification_status(),
                    clock,
                },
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
                SessionParentState {
                    icon_catalog: &self.icon_catalog,
                    window_placement: &self.window_placement,
                },
            ),
            GroupMenuTopic::Settings => match group_menus.card(key, config, clock) {
                CardOffer::Card(hover_card) => Some(hover_card),
                CardOffer::NoCard => menus.bottom_start.settings.card(
                    key,
                    config,
                    clock,
                    self.settings_state(group_menus),
                ),
            },
            GroupMenuTopic::SessionPower => menus.top_end.session_power.card(
                key,
                config,
                clock,
                menus
                    .bottom_end
                    .session
                    .idle_control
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

struct StylingFactsOfBackend;

impl CompositorBackendConsumer for StylingFactsOfBackend {
    type Outcome = CompositorStylingFacts;

    fn consume_backend<Backend: CompositorBackend>(
        self,
        backend: Backend,
    ) -> CompositorStylingFacts {
        CompositorStylingFacts::from(&backend)
    }
}
