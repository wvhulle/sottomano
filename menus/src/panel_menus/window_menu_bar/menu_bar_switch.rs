use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::Element;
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
    hover_cards::hover_card_body::{Section, SectionWidget, hover_card_source_delivery::HoverCard},
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::desktop_windows_apps::x11_window_menu_properties::X11MenuLookupError;
use sottomano_toml_config::{Config, severity::Severity};

use crate::group_indicators::{
    node_tree::{
        CardedNode, GestureResponse, IndicatorState, NodeAction, NodeGesture, NodeGestures,
        NodePlace, NodeStateMessage, PanelItem, PanelNode, PlacedReading,
    },
    toggle_control::{SwitchPosition, SwitchPresses},
};

pub(super) const MENU_BAR_USE_NAME: &str = "App menus in panel";

pub(super) const MENU_BAR_LAYOUT_NAME: &str = "One panel button per menu";

pub(super) const MENU_LOOKUP_NAME: &str = "Menu lookup";

const FAILED_LOOKUP_LOOK: StatusLook = StatusLook {
    severity: Severity::Critical,
    activity: Activity::Off,
};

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
    gestures: NodeGestures<'node, Message>,
    place: NodePlace,
) -> Element<'node, Message> {
    let icon_view = move || IconGlyph::from(glyph).view(config.theme.font.icon_size_px, text_color);
    let value_view = gestures.power_glyph().view(config);
    match place {
        NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => gestures
            .menu_row(MenuRow::new(
                MenuRowContent::new(name)
                    .icon(move |_engagement| icon_view())
                    .value(value_view)
                    .toggles(state.toggles(config)),
            ))
            .view(layout, menu_metrics(config)),
        NodePlace::PanelItem => PanelItem::new(icon_view())
            .value(value_view)
            .pressed_by(gestures)
            .view(state, config),
        NodePlace::Handle(_) => value_view,
    }
}

fn switch_gestures<'node, Message>(
    position: SwitchPosition,
    presses: SwitchPresses,
    pressed: Message,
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
                message: pressed,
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
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        place: NodePlace,
    ) -> Element<'node, MenuBarUseMessage> {
        toggle_row_view(
            config,
            MENU_BAR_USE_NAME,
            Phosphor::Browser(Weight::Regular),
            &self.state,
            self.gestures(config, place),
            place,
        )
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _place: NodePlace,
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
            MenuBarUseMessage::State(message) => self.state.update(message),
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
        input: Self::Input<'node>,
    ) -> HoverCard {
        self.gestures(config, input).hover_card(Vec::new())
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
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        place: NodePlace,
    ) -> Element<'node, MenuBarLayoutMessage> {
        toggle_row_view(
            config,
            MENU_BAR_LAYOUT_NAME,
            Phosphor::Tabs(Weight::Regular),
            &self.state,
            self.gestures(config, place),
            place,
        )
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _place: NodePlace,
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
            MenuBarLayoutMessage::State(message) => self.state.update(message),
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
        input: Self::Input<'node>,
    ) -> HoverCard {
        self.gestures(config, input).hover_card(Vec::new())
    }
}

pub struct MenuLookupFailureRow {
    pub state: IndicatorState,
}

impl MenuLookupFailureRow {
    #[must_use]
    pub fn sections(&self, lookup_failure: &X11MenuLookupError) -> Vec<Section> {
        vec![Section::new(
            "Error",
            SectionWidget::paragraph(lookup_failure.to_string()),
        )]
    }
}

impl PanelNode for MenuLookupFailureRow {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, X11MenuLookupError>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, X11MenuLookupError>,
    ) -> Element<'node, NodeStateMessage> {
        let icon_view = move || -> Element<'node, NodeStateMessage> {
            status_glyph(
                Phosphor::Warning(Weight::Regular).into(),
                FAILED_LOOKUP_LOOK,
                config.theme.font.icon_size_px,
            )
        };
        let value_view = || -> Element<'node, NodeStateMessage> {
            panel_text(&config.theme.font, "failed")
                .style(FAILED_LOOKUP_LOOK.text_style())
                .into()
        };
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(MENU_LOOKUP_NAME)
                    .icon(move |_engagement| icon_view())
                    .value(value_view())
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view())
                .value(value_view())
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl CardedNode for MenuLookupFailureRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(MENU_LOOKUP_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::Input<'node>,
    ) -> HoverCard {
        self.gestures(config, input)
            .hover_card(self.sections(input.reading))
    }
}
