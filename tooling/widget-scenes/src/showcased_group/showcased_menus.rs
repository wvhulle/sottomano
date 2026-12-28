use std::{collections::HashMap, path::Path};

use corredo::popovers::{IconColumn, MenuRowLayout};
use iced::{Element, Task};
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
        CardOffer, CascadeGroup, MenuFocus, NodeAction, NodeStateChange, NodeStateMessage,
        NodeTarget,
    },
    group_menus::{
        group_menu_settings::GroupMenuSettingsPanel,
        group_menu_state::{GroupMenuMessage, GroupMenuTopic, NodeStates},
        group_menu_view::MenuHandleLook,
    },
    menu_update::ShellRequest,
};
use sottomano_shell_themes::theme_overrides::LayerOverrides;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::PopupMessage,
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupInstance},
    menu_handles::node_key::NodeKey,
    node_paths::group_paths::GroupPath,
    notification_toasts::toast_preferences::{AlertSound, ToastArrangement},
    window_list::workspace_window_rows::WindowList,
    workspace_switcher::switcher_state::WorkspaceSwitcher,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_system_readings::desktop_windows_apps::{
    desktop_entries::DesktopEntries, window_edge_placement::Placement,
};
use sottomano_toml_config::{Config, SecretPaths, screen_edges::Position};
use sottomano_top_center_zone::agenda_menu::notification_group::pending_notifications::NotificationStatus;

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

pub fn node_action_task(action: NodeAction<PanelMenusMessage>) -> Task<ShowcaseMessage> {
    match action {
        NodeAction::Batch(actions) => Task::batch(actions.into_iter().map(node_action_task)),
        NodeAction::Shell(ShellRequest::ChooseShellTheme(theme)) => {
            Task::done(ShowcaseMessage::ShellThemeChosen(theme))
        }
        NodeAction::Shell(ShellRequest::InspectRow(indicator)) => {
            Task::done(ShowcaseMessage::NodeStates(GroupMenuMessage::InspectRow {
                menu: GroupMenuTopic::from(&GroupPath::from(&indicator)),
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
    pub fn sole_groups(&self, config: &Config, clock: Clock) -> Vec<GroupPath> {
        self.menus
            .cascade_groups(
                self.topic.into(),
                self.shell_readings(LayerOverrides::default()),
                config,
                clock,
                MenuRowLayout::in_panel(IconColumn::Reserved),
                &[],
            )
            .into_iter()
            .map(|cascade_group| cascade_group.path)
            .filter(|group| self.families.contains(&IndicatorGroupFamily::from(group)))
            .filter(|group| IndicatorGroupInstance::from(group) == IndicatorGroupInstance::Sole)
            .collect()
    }

    pub fn pin_groups(&mut self, pinned_groups: Vec<GroupPath>, config: &Config, clock: Clock) {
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
                menu_output: SHOWCASE_OUTPUT,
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
                    menu_output: SHOWCASE_OUTPUT,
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
        let mut menus = PanelMenus::new(config, &SecretPaths::default(), compositor_rules, clock);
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
                    menu_output: SHOWCASE_OUTPUT,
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
                menu_output: SHOWCASE_OUTPUT,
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

    fn shell_readings(&self, menu_overrides: LayerOverrides) -> ShellReadings<'_> {
        ShellReadings {
            desktop_entries: &self.desktop_entries,
            icon_catalog: &self.icon_catalog,
            outputs: &self.outputs,
            window_placement: &self.window_placement,
            notification_status: Self::notification_status(),
            menu_overrides,
            workspace_switcher: &self.workspace_switcher,
            window_list: &self.window_list,
            toast_arrangement: ToastArrangement::BesideSender,
            menu_output: SHOWCASE_OUTPUT,
        }
    }

    pub fn handle_look(&self, clock: Clock) -> MenuHandleLook {
        self.menus.handle_look(
            self.topic.into(),
            self.shell_readings(LayerOverrides::default()),
            clock,
        )
    }

    #[must_use]
    pub fn panel_items<'view>(
        &'view self,
        config: &'view Config,
        group_menus: &'view NodeStates,
        clock: Clock,
    ) -> Element<'view, GroupEvent> {
        self.menus
            .menu_view(
                self.topic.into(),
                self.shell_readings(group_menus.appearance_group.layer.overrides),
                config,
                clock,
            )
            .map(lifted)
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
        let menu_groups = self
            .menus
            .cascade_groups(
                self.topic.into(),
                self.shell_readings(group_menus.appearance_group.layer.overrides),
                config,
                clock,
                layout,
                open_submenus,
            )
            .into_iter()
            .map(|cascade_group| cascade_group.map(lifted));
        let menu_settings = (self.topic == GroupMenuTopic::Settings)
            .then(|| {
                GroupMenuSettingsPanel {
                    node_states: group_menus,
                }
                .cascade_groups(config, clock, layout, open_submenus)
                .map(|cascade_group| {
                    cascade_group.map(|message| {
                        GroupEvent::from(IndicatorGroupInteraction::GroupMenus(message))
                    })
                })
            })
            .into_iter()
            .flatten();
        menu_groups
            .chain(menu_settings)
            .filter(|group| {
                self.families
                    .contains(&IndicatorGroupFamily::from(&group.path))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        card_target: &NodeTarget,
        config: &Config,
        group_menus: &NodeStates,
        clock: Clock,
    ) -> CardOffer {
        match group_menus.card(card_target, config, clock) {
            CardOffer::NoCard => self.menus.card(
                GroupMenuTopic::from(&GroupPath::from(card_target)).into(),
                card_target,
                self.shell_readings(group_menus.appearance_group.layer.overrides),
                config,
                clock,
            ),
            settings_card @ CardOffer::Card(_) => settings_card,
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
