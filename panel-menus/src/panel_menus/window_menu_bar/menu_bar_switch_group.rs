use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::logged_failure_task, clock::Clock, sqlite_singleton_flag,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::menu_bar_switch_indicators::MenuBarSwitchKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::desktop_windows_apps::{
    focused_window_menu_bar::FocusedMenuBar, x11_window_menu_properties::X11MenuLookupError,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    menu_bar_switch::{
        MenuBarLayoutSwitch, MenuBarUseSwitch, WindowMenuBarLayout, WindowMenuBarUse,
    },
    menu_lookup_failure::MenuLookupFailure,
};

#[derive(Debug, Clone, Copy)]
pub enum MenuBarSwitchPress {
    MenuBarUse,
    MenuBarLayout,
}

#[derive(Debug, Clone)]
pub enum WindowMenuBarSwitchMessage {
    MenuBarUseLoaded(WindowMenuBarUse),
    MenuBarLayoutLoaded(WindowMenuBarLayout),
    Indicator(KeyedChildEvent<MenuBarSwitchKey, MenuBarSwitchPress>),
    State(NodeStateMessage),
}

pub enum MenuLookup<'parent> {
    Working,
    Failed(&'parent X11MenuLookupError),
}

#[derive(Clone, Copy)]
pub struct MenuBarSwitchInput<'parent> {
    pub menu_bar_use: WindowMenuBarUse,
    pub menu_bar_layout: WindowMenuBarLayout,
    pub focused_menu_bar: &'parent FocusedMenuBar,
}

impl<'parent> MenuBarSwitchInput<'parent> {
    #[must_use]
    pub const fn lookup(&self) -> MenuLookup<'parent> {
        match (self.menu_bar_use, self.focused_menu_bar) {
            (WindowMenuBarUse::Enabled, FocusedMenuBar::LookupFailed(lookup_failure)) => {
                MenuLookup::Failed(lookup_failure)
            }
            (WindowMenuBarUse::Enabled | WindowMenuBarUse::Disabled, _) => MenuLookup::Working,
        }
    }
}

pub struct WindowMenuBarSwitch {
    pub menu_bar_use: WindowMenuBarUse,
    pub menu_bar_layout: WindowMenuBarLayout,
    pub indicators: ChildNodes<WindowMenuBarSwitch>,
    pub state: GroupState,
}

impl Default for WindowMenuBarSwitch {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::WindowMenuBarSwitch,
        ));
        Self {
            menu_bar_use: WindowMenuBarUse::default(),
            menu_bar_layout: WindowMenuBarLayout::default(),
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    MenuBarSwitchKey::MenuBarUse,
                    MenuBarUseSwitch::default(),
                )
                .quiet(
                    &state,
                    MenuBarSwitchKey::MenuBarLayout,
                    MenuBarLayoutSwitch::default(),
                )
                .quiet(
                    &state,
                    MenuBarSwitchKey::LookupFailure,
                    MenuLookupFailure::default(),
                ),
            state,
        }
    }
}

impl From<KeyedChildEvent<MenuBarSwitchKey, MenuBarSwitchPress>> for WindowMenuBarSwitchMessage {
    fn from(event: KeyedChildEvent<MenuBarSwitchKey, MenuBarSwitchPress>) -> Self {
        WindowMenuBarSwitchMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for WindowMenuBarSwitchMessage {
    fn from(message: NodeStateMessage) -> Self {
        WindowMenuBarSwitchMessage::State(message)
    }
}

impl Index<MenuBarSwitchKey> for WindowMenuBarSwitch {
    type Output = dyn IndicatorNode<WindowMenuBarSwitch>;

    fn index(&self, key: MenuBarSwitchKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for WindowMenuBarSwitch {
    type ChildKey = MenuBarSwitchKey;
    type Child = dyn IndicatorNode<WindowMenuBarSwitch>;
    type ChildMessage = MenuBarSwitchPress;
    type ChildInput<'parent> = MenuBarSwitchInput<'parent>;
    type Message = WindowMenuBarSwitchMessage;

    fn child_keys(&self) -> impl Iterator<Item = MenuBarSwitchKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for WindowMenuBarSwitch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::WindowMenuBarSwitch.title())
    }
}

impl WindowMenuBarSwitch {
    const fn input<'parent>(
        &self,
        focused_menu_bar: &'parent FocusedMenuBar,
    ) -> MenuBarSwitchInput<'parent> {
        MenuBarSwitchInput {
            menu_bar_use: self.menu_bar_use,
            menu_bar_layout: self.menu_bar_layout,
            focused_menu_bar,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        focused_menu_bar: &'node FocusedMenuBar,
    ) -> Vec<MenuItem<'node, WindowMenuBarSwitchMessage>> {
        self.indicators.menu_rows(
            self.input(focused_menu_bar),
            &self.state,
            config,
            clock,
            layout,
        )
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        focused_menu_bar: &'node FocusedMenuBar,
    ) -> Element<'node, WindowMenuBarSwitchMessage> {
        let look = match self.input(focused_menu_bar).lookup() {
            MenuLookup::Failed(_) => StatusLook {
                activity: Activity::Off,
                severity: Severity::Critical,
            },
            MenuLookup::Working => StatusLook::default(),
        };
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: status_glyph(
                    Phosphor::CursorClick(Weight::Regular).into(),
                    look,
                    config.theme.font.icon_size_px,
                ),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            self.input(focused_menu_bar),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        focused_menu_bar: &FocusedMenuBar,
    ) -> CardOffer {
        self.indicators
            .named_card(row, self.input(focused_menu_bar), config, clock)
    }

    pub fn update(
        &mut self,
        message: WindowMenuBarSwitchMessage,
    ) -> NodeAction<WindowMenuBarSwitchMessage> {
        match message {
            WindowMenuBarSwitchMessage::MenuBarUseLoaded(menu_bar_use) => {
                self.menu_bar_use = menu_bar_use;
                NodeAction::None
            }
            WindowMenuBarSwitchMessage::MenuBarLayoutLoaded(menu_bar_layout) => {
                self.menu_bar_layout = menu_bar_layout;
                NodeAction::None
            }
            WindowMenuBarSwitchMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(MenuBarSwitchPress::MenuBarUse) => {
                    self.menu_bar_use = self.menu_bar_use.toggled();
                    logged_failure_task(
                        "singleton flag: save".to_owned(),
                        sqlite_singleton_flag::save(self.menu_bar_use),
                    )
                    .into()
                }
                ChildEvent::Node(MenuBarSwitchPress::MenuBarLayout) => {
                    self.menu_bar_layout = self.menu_bar_layout.toggled();
                    logged_failure_task(
                        "singleton flag: save".to_owned(),
                        sqlite_singleton_flag::save(self.menu_bar_layout),
                    )
                    .into()
                }
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            WindowMenuBarSwitchMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
