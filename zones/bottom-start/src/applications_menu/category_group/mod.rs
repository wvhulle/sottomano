pub mod app_launcher_indicator;

use std::{borrow::Cow, collections::BTreeSet};

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{Alignment, Element, widget::Row};
use sottomano_compositor_model::compositor_requests::CompositorRequest;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeTarget,
            PanelItem, PanelNode, PinState,
        },
        row_selection::RowSelection,
    },
    group_menus::group_menu_state::sqlite_panel_pins::{StoredGroupInstance, StoredIndicatorName},
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, terminal_command::TerminalCommand},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{Section, shown_hover_card::HoverCard},
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_key::{
        IndicatorGroupFamily, IndicatorGroupInstance, IndicatorGroupKey, NodeName,
    },
    shell_theme::{
        engaged_looks::glyph_looks, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::desktop_windows_apps::desktop_entry_app_catalog::{
    AppCategory, LaunchSurface, LaunchableApp,
};
use sottomano_toml_config::Config;

use self::app_launcher_indicator::{AppLauncherIndicator, AppWindowsShown, LauncherAppMessage};
use super::app_ranking::{AppLaunchUsage, apps_in_order};
use crate::settings_menu::launcher_settings_group::launcher_options::CategoryAppOrder;

const fn category_glyph(category: AppCategory) -> Phosphor {
    match category {
        AppCategory::Development => Phosphor::Code(Weight::Regular),
        AppCategory::Education => Phosphor::GraduationCap(Weight::Regular),
        AppCategory::Game => Phosphor::GameController(Weight::Regular),
        AppCategory::Graphics => Phosphor::Palette(Weight::Regular),
        AppCategory::Multimedia => Phosphor::FilmStrip(Weight::Regular),
        AppCategory::Network => Phosphor::Globe(Weight::Regular),
        AppCategory::Office => Phosphor::Briefcase(Weight::Regular),
        AppCategory::Science => Phosphor::Atom(Weight::Regular),
        AppCategory::Settings => Phosphor::Gear(Weight::Regular),
        AppCategory::System => Phosphor::Cpu(Weight::Regular),
        AppCategory::Utility => Phosphor::Wrench(Weight::Regular),
        AppCategory::Other => Phosphor::DotsThree(Weight::Regular),
    }
}

fn launch_request(app: &LaunchableApp, config: &Config) -> CompositorRequest {
    let launch = app.launch.clone();
    match app.launch_surface {
        LaunchSurface::Terminal => TerminalCommand::running(config, launch).into(),
        LaunchSurface::Graphical => CompositorRequest::Spawn(launch),
    }
}

#[derive(Debug, Clone)]
pub enum CategoryGroupMessage {
    App(String, LauncherAppMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CategoryGroupMessage {
    fn from(message: NodeStateMessage) -> Self {
        CategoryGroupMessage::State(message)
    }
}

#[derive(Clone, Copy)]
pub struct CategoryFromParent<'parent> {
    pub usage: &'parent AppLaunchUsage,
    pub category_app_order: CategoryAppOrder,
    pub icon_catalog: &'parent IconCatalog,
}

pub struct CategoryGroup {
    pub category: AppCategory,
    pub state: GroupState,
    pub apps: Vec<LaunchableApp>,
    pub pinned: BTreeSet<String>,
}

impl From<AppCategory> for CategoryGroup {
    fn from(category: AppCategory) -> Self {
        Self {
            category,
            state: GroupState::from(IndicatorGroupKey {
                family: IndicatorGroupFamily::AppLaunchers,
                instance: IndicatorGroupInstance::Durable(Cow::Borrowed(category.stored_name())),
            }),
            apps: Vec::new(),
            pinned: BTreeSet::new(),
        }
    }
}

impl CategoryGroup {
    fn app_state(&self, app_id: &str) -> IndicatorState {
        IndicatorState {
            pin: if self.pinned.contains(app_id) {
                PinState::Pinned
            } else {
                PinState::Unpinned
            },
            ..IndicatorState::from(
                self.state
                    .row_key(&NodeName::Named(Cow::Owned(app_id.to_owned()))),
            )
        }
    }

    fn indicator<'group>(
        &'group self,
        app: &'group LaunchableApp,
        usage: &'group AppLaunchUsage,
    ) -> AppLauncherIndicator<'group> {
        AppLauncherIndicator {
            state: self.app_state(&app.app_id),
            app,
            open_windows: match usage.open_windows.get(&app.app_id) {
                Some(open_windows) => AppWindowsShown::Open(open_windows),
                None => AppWindowsShown::NoneOpen,
            },
        }
    }

    fn app_menu_item<'node>(
        &self,
        app: &LaunchableApp,
        config: &Config,
        layout: MenuRowLayout,
        input: CategoryFromParent<'_>,
    ) -> MenuItem<'node, CategoryGroupMessage> {
        let app_id = app.app_id.clone();
        self.indicator(app, input.usage)
            .menu_item(config, layout, input.icon_catalog, &self.state)
            .map(move |message| CategoryGroupMessage::App(app_id.clone(), message))
    }

    #[must_use]
    pub fn rows_view<'node>(
        &self,
        config: &Config,
        layout: MenuRowLayout,
        input: CategoryFromParent<'_>,
    ) -> Vec<MenuItem<'node, CategoryGroupMessage>> {
        apps_in_order(
            &self.apps,
            input.category_app_order,
            &input.usage.most_used_app_ids,
        )
        .into_iter()
        .map(|app| self.app_menu_item(app, config, layout, input))
        .collect()
    }

    #[must_use]
    pub fn named_app_menu_item<'node>(
        &self,
        app_id: &str,
        config: &Config,
        layout: MenuRowLayout,
        input: CategoryFromParent<'_>,
    ) -> Option<MenuItem<'node, CategoryGroupMessage>> {
        let app = self.apps.iter().find(|app| app.app_id == app_id)?;
        Some(self.app_menu_item(app, config, layout, input))
    }

    #[must_use]
    pub fn card(
        &self,
        app_id: &str,
        config: &Config,
        clock: Clock,
        usage: &AppLaunchUsage,
        package_sections: Vec<Section>,
    ) -> Option<HoverCard> {
        let app = self.apps.iter().find(|app| app.app_id == app_id)?;
        Some(
            self.indicator(app, usage)
                .hover_card(config, clock, package_sections),
        )
    }

    fn pinned_app_views<'node>(
        &self,
        config: &Config,
        input: CategoryFromParent<'_>,
    ) -> Vec<Element<'node, CategoryGroupMessage>> {
        self.apps
            .iter()
            .map(|app| self.indicator(app, input.usage))
            .filter(|indicator| {
                RowSelection::Pinned.admits(indicator.state.effective_pin(&self.state))
            })
            .map(|indicator| {
                let app_id = indicator.app.app_id.clone();
                indicator
                    .panel_item(config, input.icon_catalog, &self.state)
                    .map(move |message| CategoryGroupMessage::App(app_id.clone(), message))
            })
            .collect()
    }

    fn update_app_state(
        &mut self,
        app_id: String,
        message: NodeStateMessage,
    ) -> NodeAction<CategoryGroupMessage> {
        let mut app_state = self.app_state(&app_id);
        let action = app_state.update(message, &self.state);
        match app_state.pin {
            PinState::Pinned => {
                self.pinned.insert(app_id);
            }
            PinState::Unpinned => {
                self.pinned.remove(&app_id);
            }
        }
        action
    }
}

impl PanelNode for CategoryGroup {
    type Message = CategoryGroupMessage;
    type FromParent<'parent> = CategoryFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CategoryGroupMessage> {
        let icon_size_px = config.theme.font.icon_size_px;
        let glyph = IconGlyph::from(category_glyph(self.category));
        match placement {
            DrawPlacement::GroupRow(layout) | DrawPlacement::IndicatorRow(layout) => MenuRow::new(
                MenuRowContent::new(self.category.title())
                    .icon(glyph_looks(glyph, StatusLook::default(), icon_size_px))
                    .toggles(self.state.toggles(config, [])),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(glyph.view(icon_size_px, text_color))
                        .group_view(&self.state, config)
                });
                Row::with_children(
                    headline
                        .into_iter()
                        .chain(self.pinned_app_views(config, from_parent)),
                )
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => glyph.view(icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: CategoryGroupMessage,
        config: &Config,
        _clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CategoryGroupMessage> {
        match message {
            CategoryGroupMessage::App(app_id, LauncherAppMessage::Launch) => {
                match self.apps.iter().find(|app| app.app_id == app_id) {
                    Some(app) => NodeAction::Batch(vec![
                        NodeAction::Shell(ShellRequest::DismissMenu),
                        NodeAction::Shell(ShellRequest::Compositor(launch_request(app, config))),
                    ]),
                    None => NodeAction::None,
                }
            }
            CategoryGroupMessage::App(_, LauncherAppMessage::JumpToWindow(window)) => {
                NodeAction::Batch(vec![
                    NodeAction::Shell(ShellRequest::DismissMenu),
                    NodeAction::Shell(ShellRequest::Compositor(CompositorRequest::FocusWindow(
                        window,
                    ))),
                ])
            }
            CategoryGroupMessage::App(app_id, LauncherAppMessage::State(message)) => {
                self.update_app_state(app_id, message)
            }
            CategoryGroupMessage::State(NodeStateMessage::Addressed(
                NodeTarget::Row(key),
                change,
            )) if key.group == self.state.key => {
                self.update_app_state(key.name.into_owned(), NodeStateMessage::Change(change))
            }
            CategoryGroupMessage::State(NodeStateMessage::Restore(stored)) => {
                let own_instance = StoredGroupInstance::from(&self.state.key.instance);
                self.pinned = stored
                    .pins
                    .iter()
                    .filter(|pin| {
                        pin.group_family == self.state.key.family
                            && pin.group_instance == own_instance
                    })
                    .filter_map(|pin| match &pin.indicator_name {
                        StoredIndicatorName::Indicator(app_id) => Some(app_id.clone()),
                        StoredIndicatorName::WholeGroup => None,
                    })
                    .collect();
                self.state.update(NodeStateMessage::Restore(stored))
            }
            CategoryGroupMessage::State(message) => self.state.update(message),
        }
    }
}
