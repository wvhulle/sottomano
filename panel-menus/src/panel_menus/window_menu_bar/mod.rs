use sottomano_surfaces::shell_theme::{
    engaged_looks::glyph_looks, menu_row_metrics::menu_metrics, status_look::StatusLook,
};
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::SessionBus;

pub mod inline_top_menus;
pub mod menu_bar_switch;
pub mod menu_bar_switch_group;
pub mod menu_lookup_failure;
pub mod top_menu_glyphs;

use corredo::popovers::{
    IconColumn, MenuEntry, MenuRow, MenuRowContent, MenuRowLayout, MenuSubmenu,
};
use iced::{
    Subscription, Task,
    futures::{Stream, stream},
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{CascadeGroup, DrawPlacement, NodeAction, PanelNode},
    group_menus::{
        group_menu_state::MenuTopicPresence,
        menu_node_entries::{
            PressDismissal, menu_icon_side_px, menu_node_icon_requests, press_dismissal,
            pressed_node, submenu_node_entries,
        },
    },
};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, sqlite_singleton_flag},
    icon_catalog::{
        drawable_icon_catalog::{DrawableIconSources, IconCatalog},
        pixmap_handles::PixmapHandles,
    },
    menu_handles::node_key::NodeKey,
};
use sottomano_system_commands::{
    desktop_windows_apps::{
        dbusmenu_item_events::{click_dbusmenu_item, prepare_dbusmenu_submenus},
        gtk_action_activation::activate_gtk_action,
    },
    sink_write_errors::BusWriteError,
};
use sottomano_system_readings::{
    desktop_windows_apps::{
        application_menu_nodes::{DbusMenuItemId, MenuActivation, MenuItemId, MenuLabel, MenuNode},
        appmenu_registrar_server::{self, RegisteredMenuBar},
        dbusmenu_menu_bar_layout::DbusMenuLocation,
        focused_window_menu_bar::{
            FocusedMenuBar, FocusedWindowIdentity, MenuActivationRoute, MenuBarQuery,
            focused_menu_bar_updates,
        },
        gtk_menus_menu_bar::{GtkActionGroups, GtkMenuActivation},
    },
    theme_icons::icon_requests::IconRequest,
};
use sottomano_toml_config::Config;

use self::{
    menu_bar_switch::{
        MenuBarLayoutMessage, MenuBarUseMessage, WindowMenuBarLayout, WindowMenuBarUse,
    },
    menu_bar_switch_group::{WindowMenuBarSwitch, WindowMenuBarSwitchMessage},
    top_menu_glyphs::top_menu_glyph,
};
use crate::group_events::GroupEvent;

pub struct WindowMenuBar {
    pub switch: WindowMenuBarSwitch,
    registered_menu_bars: Vec<RegisteredMenuBar>,
    focused_window: FocusedWindowIdentity,
    focused_menu_bar: FocusedMenuBar,
    pixmap_handles: PixmapHandles,
}

impl Default for WindowMenuBar {
    fn default() -> Self {
        Self {
            switch: WindowMenuBarSwitch::default(),
            registered_menu_bars: Vec::new(),
            focused_window: FocusedWindowIdentity::NoFocusedWindow,
            focused_menu_bar: FocusedMenuBar::NoFocusedWindow,
            pixmap_handles: PixmapHandles::default(),
        }
    }
}

#[derive(Debug)]
pub enum WindowMenuBarMessage {
    Switch(WindowMenuBarSwitchMessage),
    RegistrationsChanged(Vec<RegisteredMenuBar>),
    MenuBarChanged(FocusedMenuBar),
    SubmenusPrepared,
}

#[derive(Debug, Clone)]
pub enum WindowMenuBarInteraction {
    ItemPressed(MenuItemId),
    Switch(WindowMenuBarSwitchMessage),
}

#[derive(Debug, Clone)]
pub enum WindowMenuBarRequest {
    ClickDbusMenuItem {
        location: DbusMenuLocation,
        item_id: DbusMenuItemId,
    },
    ActivateGtkAction {
        action_groups: GtkActionGroups,
        activation: GtkMenuActivation,
    },
}

impl WindowMenuBarRequest {
    pub async fn send(self, session_bus: zbus::Connection) -> Result<(), BusWriteError> {
        match self {
            WindowMenuBarRequest::ClickDbusMenuItem { location, item_id } => {
                click_dbusmenu_item(session_bus, location, item_id).await
            }
            WindowMenuBarRequest::ActivateGtkAction {
                action_groups,
                activation,
            } => activate_gtk_action(session_bus, action_groups, activation).await,
        }
    }
}

pub enum Action {
    None,
    Run(Task<WindowMenuBarMessage>),
    Switch(NodeAction<WindowMenuBarSwitchMessage>),
    Activate {
        request: WindowMenuBarRequest,
        dismissal: PressDismissal,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SubmenuPreparation {
    session_bus: SessionBus,
    location: DbusMenuLocation,
    top_menu_ids: Vec<DbusMenuItemId>,
}

fn prepared_submenus(
    preparation: &SubmenuPreparation,
) -> impl Stream<Item = WindowMenuBarMessage> + Send + use<> {
    let preparation = preparation.clone();
    stream::once(async move {
        prepare_dbusmenu_submenus(
            preparation.session_bus.connection.clone(),
            preparation.location,
            preparation.top_menu_ids,
        )
        .await;
        WindowMenuBarMessage::SubmenusPrepared
    })
}

impl WindowMenuBar {
    pub fn load() -> Task<WindowMenuBarMessage> {
        Task::batch([
            Task::perform(
                sqlite_singleton_flag::load(WindowMenuBarUse::default()),
                |menu_bar_use| {
                    WindowMenuBarMessage::Switch(WindowMenuBarSwitchMessage::MenuBarUse(
                        MenuBarUseMessage::Loaded(menu_bar_use),
                    ))
                },
            ),
            Task::perform(
                sqlite_singleton_flag::load(WindowMenuBarLayout::default()),
                |menu_bar_layout| {
                    WindowMenuBarMessage::Switch(WindowMenuBarSwitchMessage::MenuBarLayout(
                        MenuBarLayoutMessage::Loaded(menu_bar_layout),
                    ))
                },
            ),
        ])
    }

    #[must_use]
    pub fn shows_top_menus(&self) -> bool {
        self.switch.menu_bar_use.menu_bar_use == WindowMenuBarUse::Enabled
            && matches!(self.focused_menu_bar, FocusedMenuBar::Shown(_))
    }

    pub fn observe_focused_window(&mut self, focused_window: FocusedWindowIdentity) {
        if focused_window == self.focused_window
            || focused_window == FocusedWindowIdentity::NoFocusedWindow
        {
            return;
        }
        self.focused_window = focused_window;
        self.focused_menu_bar = FocusedMenuBar::NotExported;
    }

    fn top_menus(&self) -> &[MenuNode] {
        match &self.focused_menu_bar {
            FocusedMenuBar::Shown(shown_menu_bar) => &shown_menu_bar.top_menus,
            FocusedMenuBar::NotExported
            | FocusedMenuBar::NoFocusedWindow
            | FocusedMenuBar::LookupFailed(_) => &[],
        }
    }

    pub fn subscription(
        &self,
        session_bus: &SessionBus,
        window_menu_bar_presence: MenuTopicPresence,
    ) -> Subscription<WindowMenuBarMessage> {
        if self.switch.menu_bar_use.menu_bar_use == WindowMenuBarUse::Disabled {
            return Subscription::none();
        }
        let registrar = Subscription::run_with(session_bus.clone(), |session_bus| {
            appmenu_registrar_server::registrations(session_bus)
        })
        .map(WindowMenuBarMessage::RegistrationsChanged);
        let menu_bar_query = MenuBarQuery {
            session_bus: session_bus.clone(),
            focused_window: self.focused_window.clone(),
            registered_menu_bars: self.registered_menu_bars.clone(),
        };
        let submenu_preparation = match &self.focused_menu_bar {
            FocusedMenuBar::Shown(shown_menu_bar) => match &shown_menu_bar.activation_route {
                MenuActivationRoute::DbusMenu(location) => match window_menu_bar_presence {
                    MenuTopicPresence::RecentlyOpen => Subscription::run_with(
                        SubmenuPreparation {
                            session_bus: session_bus.clone(),
                            location: location.clone(),
                            top_menu_ids: shown_menu_bar
                                .top_menus
                                .iter()
                                .filter_map(|top_menu| match top_menu.activation {
                                    MenuActivation::Dbusmenu(item) => Some(item),
                                    MenuActivation::GtkAction(_) | MenuActivation::Inert => None,
                                })
                                .collect(),
                        },
                        prepared_submenus,
                    ),
                    MenuTopicPresence::Closed => Subscription::none(),
                },
                MenuActivationRoute::GtkActions { .. } => Subscription::none(),
            },
            FocusedMenuBar::NotExported
            | FocusedMenuBar::NoFocusedWindow
            | FocusedMenuBar::LookupFailed(_) => Subscription::none(),
        };
        Subscription::batch([
            registrar,
            Subscription::run_with(menu_bar_query, focused_menu_bar_updates)
                .map(WindowMenuBarMessage::MenuBarChanged),
            submenu_preparation,
        ])
    }

    pub fn update(
        &mut self,
        message: WindowMenuBarMessage,
        config: &Config,
        clock: Clock,
    ) -> Action {
        match message {
            WindowMenuBarMessage::Switch(message) => {
                let switched = self.switch.update(message, config, clock, ());
                if self.switch.menu_bar_use.menu_bar_use == WindowMenuBarUse::Disabled {
                    self.registered_menu_bars.clear();
                    self.focused_menu_bar = FocusedMenuBar::NotExported;
                }
                Action::Switch(switched)
            }
            WindowMenuBarMessage::RegistrationsChanged(registered_menu_bars) => {
                self.registered_menu_bars = registered_menu_bars;
                Action::None
            }
            WindowMenuBarMessage::MenuBarChanged(focused_menu_bar) => {
                self.adopt_menu_bar(focused_menu_bar);
                Action::None
            }
            WindowMenuBarMessage::SubmenusPrepared => Action::None,
        }
    }

    pub fn interact(
        &mut self,
        interaction: WindowMenuBarInteraction,
        config: &Config,
        clock: Clock,
    ) -> Action {
        match interaction {
            WindowMenuBarInteraction::ItemPressed(item_id) => {
                let dismissal = press_dismissal(self.top_menus(), item_id);
                self.item_activation(item_id, dismissal)
            }
            WindowMenuBarInteraction::Switch(message) => {
                self.update(WindowMenuBarMessage::Switch(message), config, clock)
            }
        }
    }

    #[must_use]
    pub fn switch_cascade_group<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> CascadeGroup<'node, WindowMenuBarInteraction> {
        CascadeGroup::with_rows_when_open(
            self.switch.state.key.clone(),
            self.switch.view(
                config,
                clock,
                DrawPlacement::GroupRow(layout),
                &self.focused_menu_bar,
                (),
            ),
            open_submenus,
            || {
                self.switch
                    .rows_view(config, clock, layout, &self.focused_menu_bar)
            },
        )
        .map(WindowMenuBarInteraction::Switch)
    }

    fn adopt_menu_bar(&mut self, focused_menu_bar: FocusedMenuBar) {
        if focused_menu_bar == self.focused_menu_bar {
            return;
        }
        if let FocusedMenuBar::Shown(shown_menu_bar) = &focused_menu_bar {
            self.pixmap_handles = self
                .pixmap_handles
                .refreshed(shown_menu_bar.top_menus.iter().flat_map(MenuNode::pixmaps));
        }
        self.focused_menu_bar = focused_menu_bar;
    }

    fn item_activation(&self, item_id: MenuItemId, dismissal: PressDismissal) -> Action {
        let FocusedMenuBar::Shown(shown_menu_bar) = &self.focused_menu_bar else {
            return Action::None;
        };
        let Some(pressed) = pressed_node(&shown_menu_bar.top_menus, item_id) else {
            return Action::None;
        };
        match (&shown_menu_bar.activation_route, &pressed.activation) {
            (MenuActivationRoute::DbusMenu(location), &MenuActivation::Dbusmenu(item)) => {
                Action::Activate {
                    request: WindowMenuBarRequest::ClickDbusMenuItem {
                        location: location.clone(),
                        item_id: item,
                    },
                    dismissal,
                }
            }
            (
                MenuActivationRoute::GtkActions { action_groups },
                MenuActivation::GtkAction(activation),
            ) => Action::Activate {
                request: WindowMenuBarRequest::ActivateGtkAction {
                    action_groups: action_groups.clone(),
                    activation: activation.clone(),
                },
                dismissal,
            },
            (_, MenuActivation::Inert)
            | (MenuActivationRoute::DbusMenu(_), MenuActivation::GtkAction(_))
            | (MenuActivationRoute::GtkActions { .. }, MenuActivation::Dbusmenu(_)) => Action::None,
        }
    }

    #[must_use]
    pub fn icon_requests(&self, config: &Config) -> Vec<IconRequest> {
        menu_node_icon_requests(self.top_menus(), menu_icon_side_px(config))
    }

    #[must_use]
    pub fn menu_entries(&self, config: &Config) -> Vec<MenuEntry<'static, NodeKey, GroupEvent>> {
        if self.switch.menu_bar_use.menu_bar_use == WindowMenuBarUse::Disabled {
            return Vec::new();
        }
        let icon_size_px = config.theme.font.icon_size_px;
        self.top_menus()
            .iter()
            .filter_map(|top_menu| {
                let MenuLabel::Labelled(top_menu_label) = top_menu.label.clone() else {
                    return None;
                };
                let header = MenuRow::new(MenuRowContent::new(top_menu_label.clone()).icon(
                    glyph_looks(
                        top_menu_glyph(&top_menu_label).into(),
                        StatusLook::default(),
                        icon_size_px,
                    ),
                ))
                .view(
                    MenuRowLayout::in_panel(IconColumn::Reserved),
                    menu_metrics(config),
                );
                Some(MenuSubmenu::new(NodeKey::MenuItem(top_menu.id), header).into())
            })
            .collect()
    }

    #[must_use]
    pub fn submenu_entries(
        &self,
        open_submenu: &NodeKey,
        config: &Config,
        icon_catalog: &IconCatalog,
    ) -> Vec<MenuEntry<'static, NodeKey, GroupEvent>> {
        submenu_node_entries(
            self.top_menus(),
            open_submenu,
            config,
            DrawableIconSources {
                icon_catalog,
                pixmap_handles: &self.pixmap_handles,
            },
            &|item_id| GroupEvent::from(WindowMenuBarInteraction::ItemPressed(item_id)),
        )
    }
}
