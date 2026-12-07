use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::desktop_windows_apps::{
    focused_window_menu_bar::FocusedMenuBar, x11_window_menu_properties::X11MenuLookupError,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::menu_bar_switch::{
    MENU_BAR_LAYOUT_NAME, MENU_BAR_USE_NAME, MENU_LOOKUP_NAME, MenuBarLayoutMessage,
    MenuBarLayoutRow, MenuBarUseMessage, MenuBarUseRow, MenuLookupFailureRow, WindowMenuBarLayout,
    WindowMenuBarUse,
};
use crate::{
    bottom_end_zone::services_menu::row_shown,
    group_indicators::node_tree::{
        GroupState, IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode,
        PinState, PlacedReading, Presence,
    },
};

pub struct WindowMenuBarSwitch {
    pub menu_bar_use: MenuBarUseRow,
    pub menu_bar_layout: MenuBarLayoutRow,
    pub lookup_failure: MenuLookupFailureRow,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum WindowMenuBarSwitchMessage {
    MenuBarUse(MenuBarUseMessage),
    MenuBarLayout(MenuBarLayoutMessage),
    LookupFailure(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for WindowMenuBarSwitchMessage {
    fn from(message: NodeStateMessage) -> Self {
        WindowMenuBarSwitchMessage::State(message)
    }
}

impl Default for WindowMenuBarSwitch {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::WindowMenuBarSwitch,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            menu_bar_use: MenuBarUseRow {
                menu_bar_use: WindowMenuBarUse::default(),
                state: row_state(MENU_BAR_USE_NAME),
            },
            menu_bar_layout: MenuBarLayoutRow {
                menu_bar_layout: WindowMenuBarLayout::default(),
                state: row_state(MENU_BAR_LAYOUT_NAME),
            },
            lookup_failure: MenuLookupFailureRow {
                state: row_state(MENU_LOOKUP_NAME),
            },
            state,
        }
    }
}

impl WindowMenuBarSwitch {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::WindowMenuBarSwitch.title())
    }

    #[must_use]
    pub fn lookup_failure<'input>(
        &self,
        focused_menu_bar: &'input FocusedMenuBar,
    ) -> Option<&'input X11MenuLookupError> {
        match (self.menu_bar_use.menu_bar_use, focused_menu_bar) {
            (WindowMenuBarUse::Enabled, FocusedMenuBar::LookupFailed(lookup_failure)) => {
                Some(lookup_failure)
            }
            (WindowMenuBarUse::Enabled | WindowMenuBarUse::Disabled, _) => None,
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        focused_menu_bar: &FocusedMenuBar,
    ) -> Element<'node, WindowMenuBarSwitchMessage> {
        let look = match self.lookup_failure(focused_menu_bar) {
            Some(_) => StatusLook {
                activity: Activity::Off,
                severity: Severity::Critical,
            },
            None => StatusLook::default(),
        };
        status_glyph(
            Phosphor::CursorClick(Weight::Regular).into(),
            look,
            config.theme.font.icon_size_px,
        )
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        focused_menu_bar: &'node FocusedMenuBar,
    ) -> Vec<MenuItem<'node, WindowMenuBarSwitchMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            focused_menu_bar,
            IndicatorState::menu_item,
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        focused_menu_bar: &'node FocusedMenuBar,
        placed: impl Fn(&IndicatorState, Element<'node, WindowMenuBarSwitchMessage>) -> Placed,
    ) -> Vec<Placed> {
        let shown = |pin| row_shown(place, Presence::Listed, pin);
        let failure_row = self
            .lookup_failure(focused_menu_bar)
            .filter(|_lookup_failure| shown(self.lookup_failure.state.effective_pin()))
            .map(|lookup_failure| {
                placed(
                    &self.lookup_failure.state,
                    self.lookup_failure
                        .view(
                            config,
                            clock,
                            PlacedReading {
                                reading: lookup_failure,
                                place,
                            },
                        )
                        .map(WindowMenuBarSwitchMessage::LookupFailure),
                )
            });
        [
            shown(self.menu_bar_use.state.effective_pin()).then(|| {
                placed(
                    &self.menu_bar_use.state,
                    self.menu_bar_use
                        .view(config, clock, place)
                        .map(WindowMenuBarSwitchMessage::MenuBarUse),
                )
            }),
            shown(self.menu_bar_layout.state.effective_pin()).then(|| {
                placed(
                    &self.menu_bar_layout.state,
                    self.menu_bar_layout
                        .view(config, clock, place)
                        .map(WindowMenuBarSwitchMessage::MenuBarLayout),
                )
            }),
            failure_row,
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        focused_menu_bar: &FocusedMenuBar,
    ) -> Option<HoverCard> {
        let place = NodePlace::PanelItem;
        let lookup_failure = self.lookup_failure(focused_menu_bar);
        match row {
            name if *name == NodeName::fixed(MENU_BAR_USE_NAME) => Some(
                self.menu_bar_use
                    .gestures(config, place)
                    .hover_card(Vec::new()),
            ),
            name if *name == NodeName::fixed(MENU_BAR_LAYOUT_NAME) => Some(
                self.menu_bar_layout
                    .gestures(config, place)
                    .hover_card(Vec::new()),
            ),
            name if *name == NodeName::fixed(MENU_LOOKUP_NAME) => match lookup_failure {
                Some(lookup_failure) => Some(
                    self.lookup_failure
                        .gestures(
                            config,
                            PlacedReading {
                                reading: lookup_failure,
                                place,
                            },
                        )
                        .hover_card(self.lookup_failure.sections(lookup_failure)),
                ),
                None => None,
            },
            _ => None,
        }
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WindowMenuBarSwitchMessage> {
        NodeAction::Batch(vec![
            self.menu_bar_use
                .update(MenuBarUseMessage::State(message.clone()), config, clock)
                .map(WindowMenuBarSwitchMessage::MenuBarUse),
            self.menu_bar_layout
                .update(MenuBarLayoutMessage::State(message.clone()), config, clock)
                .map(WindowMenuBarSwitchMessage::MenuBarLayout),
            self.lookup_failure
                .update(message.clone(), config, clock)
                .map(WindowMenuBarSwitchMessage::LookupFailure),
        ])
    }
}

impl PanelNode for WindowMenuBarSwitch {
    type Message = WindowMenuBarSwitchMessage;
    type Input<'input> = PlacedReading<'input, FocusedMenuBar>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: PlacedReading<'node, FocusedMenuBar>,
    ) -> Element<'node, WindowMenuBarSwitchMessage> {
        match input.place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, input.reading))
                    .value(Row::new())
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            PlacedReading {
                                reading: input.reading,
                                place: NodePlace::Handle(Engagement::default()),
                            },
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        NodePlace::PanelItem,
                        input.reading,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            NodePlace::Handle(_) => row![self.icon_view(config, input.reading)]
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: WindowMenuBarSwitchMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WindowMenuBarSwitchMessage> {
        match message {
            WindowMenuBarSwitchMessage::MenuBarUse(message) => self
                .menu_bar_use
                .update(message, config, clock)
                .map(WindowMenuBarSwitchMessage::MenuBarUse),
            WindowMenuBarSwitchMessage::MenuBarLayout(message) => self
                .menu_bar_layout
                .update(message, config, clock)
                .map(WindowMenuBarSwitchMessage::MenuBarLayout),
            WindowMenuBarSwitchMessage::LookupFailure(message) => self
                .lookup_failure
                .update(message, config, clock)
                .map(WindowMenuBarSwitchMessage::LookupFailure),
            WindowMenuBarSwitchMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            WindowMenuBarSwitchMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }
}
