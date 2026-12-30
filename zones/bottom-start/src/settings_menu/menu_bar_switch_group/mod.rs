pub mod menu_bar_switch;
pub mod menu_lookup_failure;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures, NodeStateMessage,
    group_state_changed, indicator_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::menu_bar_switch_indicators::MenuBarSwitchKey,
    menu_handles::menu_group_keys::SettingsGroupKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::desktop_windows_apps::{
    focused_window_menu_bar::FocusedMenuBar, x11_window_menu_properties::X11MenuLookupError,
};
use sottomano_toml_config::{Config, severity::Severity};

use self::{
    menu_bar_switch::{
        MenuBarLayoutSwitch, MenuBarUseSwitch, WindowMenuBarLayout, WindowMenuBarUse,
    },
    menu_lookup_failure::MenuLookupFailure,
};
use crate::settings_menu::{SettingsInput, SettingsMenu, menu_routing::SettingsMenuMessage};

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
    pub indicators: BTreeMap<MenuBarSwitchKey, Box<dyn IndicatorNode<WindowMenuBarSwitch>>>,
    pub state: GroupState,
}

impl Default for WindowMenuBarSwitch {
    fn default() -> Self {
        let state = GroupState::default();
        Self {
            indicators: {
                let indicators: [(
                    MenuBarSwitchKey,
                    Box<dyn IndicatorNode<WindowMenuBarSwitch>>,
                ); 3] = [
                    (
                        MenuBarSwitchKey::MenuBarUse,
                        Box::new(MenuBarUseSwitch::default()),
                    ),
                    (
                        MenuBarSwitchKey::MenuBarLayout,
                        Box::new(MenuBarLayoutSwitch::default()),
                    ),
                    (
                        MenuBarSwitchKey::LookupFailure,
                        Box::new(MenuLookupFailure::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for WindowMenuBarSwitch {
    type ChildKey = MenuBarSwitchKey;
    type Child = dyn IndicatorNode<WindowMenuBarSwitch>;
    type ChildMessage = MenuBarSwitchPress;
    type ChildInput<'parent> = MenuBarSwitchInput<'parent>;
    type Message = WindowMenuBarSwitchMessage;

    fn child_keys(&self) -> impl Iterator<Item = MenuBarSwitchKey> {
        self.indicators.keys().copied()
    }
}

impl Display for WindowMenuBarSwitch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::WindowMenuBarSwitch.title())
    }
}

impl GroupNode for WindowMenuBarSwitch {
    type Parent = SettingsMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: SettingsInput<'node>) -> MenuBarSwitchInput<'node> {
        input.parent_state.menu_bar
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::CursorClick(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        input: SettingsInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: status_glyph(
                self.node_glyph(),
                match input.parent_state.menu_bar.lookup() {
                    MenuLookup::Failed(_) => StatusLook {
                        activity: Activity::Off,
                        severity: Severity::Critical,
                    },
                    MenuLookup::Working => StatusLook::default(),
                },
                config.theme.font.icon_size_px,
            ),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn subscription(
        &self,
        _input: SettingsInput<'_>,
        _config: &Config,
    ) -> Subscription<WindowMenuBarSwitchMessage> {
        Subscription::none()
    }

    fn update(
        &mut self,
        group_key: &SettingsGroupKey,
        message: WindowMenuBarSwitchMessage,
        _input: SettingsInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<WindowMenuBarSwitchMessage> {
        match message {
            WindowMenuBarSwitchMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            WindowMenuBarSwitchMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            _ => NodeAction::None,
        }
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.state.liveness()
    }
}

impl From<KeyedGroupMessage<SettingsGroupKey, WindowMenuBarSwitchMessage>> for SettingsMenuMessage {
    fn from(keyed: KeyedGroupMessage<SettingsGroupKey, WindowMenuBarSwitchMessage>) -> Self {
        SettingsMenuMessage::WindowMenuBarSwitch(keyed.message)
    }
}

impl TryFrom<SettingsMenuMessage> for WindowMenuBarSwitchMessage {
    type Error = SettingsMenuMessage;

    fn try_from(message: SettingsMenuMessage) -> Result<Self, SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::WindowMenuBarSwitch(message) => Ok(message),
            other => Err(other),
        }
    }
}
