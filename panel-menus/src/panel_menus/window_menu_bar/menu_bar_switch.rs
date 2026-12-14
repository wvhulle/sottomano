use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    toggle_control::{SwitchPosition, SwitchPresses},
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::logged_failure_task,
        clock::Clock,
        sqlite_singleton_flag::{self, SingletonFlag, SingletonFlagState},
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_toml_config::Config;

pub(super) const MENU_BAR_USE_NAME: &str = "App menus in panel";

pub(super) const MENU_BAR_LAYOUT_NAME: &str = "One panel button per menu";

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

fn toggle_row_view<'node, Message: Clone + From<NodeStateMessage> + 'static>(
    config: &'node Config,
    name: &'static str,
    glyph: Phosphor,
    state: &IndicatorState,
    group_state: &GroupState,
    gestures: NodeGestures<'node, Message>,
    place: DrawPlacement,
) -> Element<'node, Message> {
    let icon_view = move || IconGlyph::from(glyph).view(config.theme.font.icon_size_px, text_color);
    let value_view = gestures.power_glyph().view(config);
    match place {
        DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
            .menu_row(MenuRow::new(
                MenuRowContent::new(name)
                    .icon(move |_engagement| icon_view())
                    .value(value_view)
                    .toggles(state.toggles(config, group_state)),
            ))
            .view(layout, menu_metrics(config)),
        DrawPlacement::PanelItem => PanelItem::new(icon_view())
            .value(value_view)
            .pressed_by(gestures)
            .view(state, group_state, config),
        DrawPlacement::Handle(_) => value_view,
    }
}

fn switch_gestures<'node, Message>(
    position: SwitchPosition,
    presses: SwitchPresses,
    switch_message: Message,
) -> NodeGestures<'node, Message> {
    NodeGestures {
        gestures: vec![NodeGesture {
            gesture: MouseGesture::LeftClick,
            does: Cow::Borrowed(match position {
                SwitchPosition::On => presses.turning_off,
                SwitchPosition::Off => presses.turning_on,
            }),
            response: GestureResponse::Switches {
                position,
                message: switch_message,
            },
        }],
    }
}

const MENU_BAR_USE_PRESSES: SwitchPresses = SwitchPresses {
    turning_on: "show the focused window's menus in a panel menu; Qt apps started afterwards hide \
                 their own menu bar",
    turning_off: "leave menus inside their windows",
};

const MENU_BAR_LAYOUT_PRESSES: SwitchPresses = SwitchPresses {
    turning_on: "show each top-level menu of the focused window in the panel",
    turning_off: "gather the top-level menus behind one panel handle",
};

pub struct MenuBarUseRow {
    pub menu_bar_use: WindowMenuBarUse,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum MenuBarUseMessage {
    Loaded(WindowMenuBarUse),
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for MenuBarUseMessage {
    fn from(message: NodeStateMessage) -> Self {
        MenuBarUseMessage::State(message)
    }
}

impl PanelNode for MenuBarUseRow {
    type Message = MenuBarUseMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, MenuBarUseMessage> {
        toggle_row_view(
            config,
            MENU_BAR_USE_NAME,
            Phosphor::Browser(Weight::Regular),
            &self.state,
            parent_state,
            self.gestures(config, ()),
            placement,
        )
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, MenuBarUseMessage> {
        switch_gestures(
            SwitchPosition::from(self.menu_bar_use),
            MENU_BAR_USE_PRESSES,
            MenuBarUseMessage::Pressed,
        )
    }

    fn update(
        &mut self,
        message: MenuBarUseMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<MenuBarUseMessage> {
        match message {
            MenuBarUseMessage::Loaded(menu_bar_use) => {
                self.menu_bar_use = menu_bar_use;
                NodeAction::None
            }
            MenuBarUseMessage::Pressed => {
                self.menu_bar_use = self.menu_bar_use.toggled();
                logged_failure_task(
                    "singleton flag: save".to_owned(),
                    sqlite_singleton_flag::save(self.menu_bar_use),
                )
                .into()
            }
            MenuBarUseMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for MenuBarUseRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(MENU_BAR_USE_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card(Vec::new())
    }
}

pub struct MenuBarLayoutRow {
    pub menu_bar_layout: WindowMenuBarLayout,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum MenuBarLayoutMessage {
    Loaded(WindowMenuBarLayout),
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for MenuBarLayoutMessage {
    fn from(message: NodeStateMessage) -> Self {
        MenuBarLayoutMessage::State(message)
    }
}

impl PanelNode for MenuBarLayoutRow {
    type Message = MenuBarLayoutMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, MenuBarLayoutMessage> {
        toggle_row_view(
            config,
            MENU_BAR_LAYOUT_NAME,
            Phosphor::Tabs(Weight::Regular),
            &self.state,
            parent_state,
            self.gestures(config, ()),
            placement,
        )
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, MenuBarLayoutMessage> {
        switch_gestures(
            SwitchPosition::from(self.menu_bar_layout),
            MENU_BAR_LAYOUT_PRESSES,
            MenuBarLayoutMessage::Pressed,
        )
    }

    fn update(
        &mut self,
        message: MenuBarLayoutMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<MenuBarLayoutMessage> {
        match message {
            MenuBarLayoutMessage::Loaded(menu_bar_layout) => {
                self.menu_bar_layout = menu_bar_layout;
                NodeAction::None
            }
            MenuBarLayoutMessage::Pressed => {
                self.menu_bar_layout = self.menu_bar_layout.toggled();
                logged_failure_task(
                    "singleton flag: save".to_owned(),
                    sqlite_singleton_flag::save(self.menu_bar_layout),
                )
                .into()
            }
            MenuBarLayoutMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for MenuBarLayoutRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(MENU_BAR_LAYOUT_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card(Vec::new())
    }
}
