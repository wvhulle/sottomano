use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{
        clock::Clock,
        sqlite_singleton_flag::{SingletonFlag, SingletonFlagState},
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_keys::menu_bar_switch_indicators::MenuBarSwitchKey,
};
use sottomano_toml_config::Config;

use super::menu_bar_switch_group::{MenuBarSwitchInput, MenuBarSwitchPress, WindowMenuBarSwitch};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowMenuBarUse {
    #[default]
    Enabled,
    Disabled,
}

impl WindowMenuBarUse {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            WindowMenuBarUse::Enabled => WindowMenuBarUse::Disabled,
            WindowMenuBarUse::Disabled => WindowMenuBarUse::Enabled,
        }
    }
}

impl SingletonFlagState for WindowMenuBarUse {
    const STORED_FLAG: SingletonFlag = SingletonFlag::WindowMenuBarUse;
    const STORED_AS_SET: Self = WindowMenuBarUse::Enabled;
    const STORED_AS_CLEARED: Self = WindowMenuBarUse::Disabled;
}

impl From<WindowMenuBarUse> for SwitchPosition {
    fn from(window_menu_bar_use: WindowMenuBarUse) -> Self {
        match window_menu_bar_use {
            WindowMenuBarUse::Enabled => SwitchPosition::On,
            WindowMenuBarUse::Disabled => SwitchPosition::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowMenuBarLayout {
    BehindHandle,
    #[default]
    InlineTopMenus,
}

impl WindowMenuBarLayout {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            WindowMenuBarLayout::BehindHandle => WindowMenuBarLayout::InlineTopMenus,
            WindowMenuBarLayout::InlineTopMenus => WindowMenuBarLayout::BehindHandle,
        }
    }
}

impl SingletonFlagState for WindowMenuBarLayout {
    const STORED_FLAG: SingletonFlag = SingletonFlag::WindowMenuBarInline;
    const STORED_AS_SET: Self = WindowMenuBarLayout::InlineTopMenus;
    const STORED_AS_CLEARED: Self = WindowMenuBarLayout::BehindHandle;
}

impl From<WindowMenuBarLayout> for SwitchPosition {
    fn from(window_menu_bar_layout: WindowMenuBarLayout) -> Self {
        match window_menu_bar_layout {
            WindowMenuBarLayout::InlineTopMenus => SwitchPosition::On,
            WindowMenuBarLayout::BehindHandle => SwitchPosition::Off,
        }
    }
}

const MENU_BAR_USE_PRESSES: SwitchPressTexts = SwitchPressTexts {
    turns_on: "show the focused window's menus in a panel menu; Qt apps started afterwards hide \
               their own menu bar",
    turns_off: "leave menus inside their windows",
};

const MENU_BAR_LAYOUT_PRESSES: SwitchPressTexts = SwitchPressTexts {
    turns_on: "show each top-level menu of the focused window in the panel",
    turns_off: "gather the top-level menus behind one panel handle",
};

pub struct MenuBarUseSwitch {
    pub state: ChildState,
    pub sections: BTreeMap<Infallible, SectionNode<MenuBarUseSwitch>>,
    pub press_states: PressStates<MenuBarUseSwitch, SwitchPosition>,
}

impl Default for MenuBarUseSwitch {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::new(),
            press_states: PressStates::<MenuBarUseSwitch, SwitchPosition>::switched(
                |_node, input| PressOffer::Offered(SwitchPosition::from(input.menu_bar_use)),
                MENU_BAR_USE_PRESSES,
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: MenuBarSwitchPress::MenuBarUse,
                },
            ),
        }
    }
}

impl Display for MenuBarUseSwitch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MenuBarSwitchKey::MenuBarUse.title())
    }
}

impl Index<Infallible> for MenuBarUseSwitch {
    type Output = SectionNode<MenuBarUseSwitch>;

    fn index(&self, section: Infallible) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for MenuBarUseSwitch {
    type ChildKey = Infallible;
    type Child = SectionNode<MenuBarUseSwitch>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MenuBarSwitchInput<'parent>;
    type Message = MenuBarSwitchPress;

    fn child_keys(&self) -> impl Iterator<Item = Infallible> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WindowMenuBarSwitch> for MenuBarUseSwitch {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: MenuBarSwitchInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, MenuBarSwitchPress> {
        IconGlyph::from(Phosphor::Browser(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: MenuBarSwitchInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, MenuBarSwitchPress> {
        ControlledValue::Uncontrolled(
            self.press_states
                .offered(self, input, config)
                .power_glyph()
                .view(config),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: MenuBarSwitchInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, MenuBarSwitchPress> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}

pub struct MenuBarLayoutSwitch {
    pub state: ChildState,
    pub sections: BTreeMap<Infallible, SectionNode<MenuBarLayoutSwitch>>,
    pub press_states: PressStates<MenuBarLayoutSwitch, SwitchPosition>,
}

impl Default for MenuBarLayoutSwitch {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::new(),
            press_states: PressStates::<MenuBarLayoutSwitch, SwitchPosition>::switched(
                |_node, input| PressOffer::Offered(SwitchPosition::from(input.menu_bar_layout)),
                MENU_BAR_LAYOUT_PRESSES,
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: MenuBarSwitchPress::MenuBarLayout,
                },
            ),
        }
    }
}

impl Display for MenuBarLayoutSwitch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MenuBarSwitchKey::MenuBarLayout.title())
    }
}

impl Index<Infallible> for MenuBarLayoutSwitch {
    type Output = SectionNode<MenuBarLayoutSwitch>;

    fn index(&self, section: Infallible) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for MenuBarLayoutSwitch {
    type ChildKey = Infallible;
    type Child = SectionNode<MenuBarLayoutSwitch>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MenuBarSwitchInput<'parent>;
    type Message = MenuBarSwitchPress;

    fn child_keys(&self) -> impl Iterator<Item = Infallible> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WindowMenuBarSwitch> for MenuBarLayoutSwitch {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: MenuBarSwitchInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, MenuBarSwitchPress> {
        IconGlyph::from(Phosphor::Tabs(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: MenuBarSwitchInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, MenuBarSwitchPress> {
        ControlledValue::Uncontrolled(
            self.press_states
                .offered(self, input, config)
                .power_glyph()
                .view(config),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: MenuBarSwitchInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, MenuBarSwitchPress> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
