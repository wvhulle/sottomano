use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_bottom_end_zone::services_menu::row_shown;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode, PinState, Presence,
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

use super::{
    menu_bar_switch::{
        MENU_BAR_LAYOUT_NAME, MENU_BAR_USE_NAME, MenuBarLayoutMessage, MenuBarLayoutRow,
        MenuBarUseMessage, MenuBarUseRow, WindowMenuBarLayout, WindowMenuBarUse,
    },
    menu_lookup_failure::{MENU_LOOKUP_NAME, MenuLookupFailureRow},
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
    pub fn lookup_failure<'parent>(
        &self,
        focused_menu_bar: &'parent FocusedMenuBar,
    ) -> Option<&'parent X11MenuLookupError> {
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

    #[must_use]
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
            DrawPlacement::MenuRow(layout),
            focused_menu_bar,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        focused_menu_bar: &'node FocusedMenuBar,
        placed: impl Fn(&IndicatorState, Element<'node, WindowMenuBarSwitchMessage>) -> Placed,
    ) -> Vec<Placed> {
        let shown = |pin| row_shown(place, Presence::Listed, pin);
        let failure_row = self
            .lookup_failure(focused_menu_bar)
            .filter(|_lookup_failure| shown(self.lookup_failure.state.effective_pin(&self.state)))
            .map(|lookup_failure| {
                placed(
                    &self.lookup_failure.state,
                    self.lookup_failure
                        .view(config, clock, place, lookup_failure, &self.state)
                        .map(WindowMenuBarSwitchMessage::LookupFailure),
                )
            });
        [
            shown(self.menu_bar_use.state.effective_pin(&self.state)).then(|| {
                placed(
                    &self.menu_bar_use.state,
                    self.menu_bar_use
                        .view(config, clock, place, (), &self.state)
                        .map(WindowMenuBarSwitchMessage::MenuBarUse),
                )
            }),
            shown(self.menu_bar_layout.state.effective_pin(&self.state)).then(|| {
                placed(
                    &self.menu_bar_layout.state,
                    self.menu_bar_layout
                        .view(config, clock, place, (), &self.state)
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
        clock: Clock,
        focused_menu_bar: &FocusedMenuBar,
    ) -> Option<HoverCard> {
        let lookup_failure = self.lookup_failure(focused_menu_bar);
        match row {
            name if *name == NodeName::fixed(MENU_BAR_USE_NAME) => {
                Some(self.menu_bar_use.hover_card(config, clock, (), &self.state))
            }
            name if *name == NodeName::fixed(MENU_BAR_LAYOUT_NAME) => Some(
                self.menu_bar_layout
                    .hover_card(config, clock, (), &self.state),
            ),
            name if *name == NodeName::fixed(MENU_LOOKUP_NAME) => match lookup_failure {
                Some(lookup_failure) => {
                    Some(
                        self.lookup_failure
                            .hover_card(config, clock, lookup_failure, &self.state),
                    )
                }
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
                .update(
                    MenuBarUseMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(WindowMenuBarSwitchMessage::MenuBarUse),
            self.menu_bar_layout
                .update(
                    MenuBarLayoutMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(WindowMenuBarSwitchMessage::MenuBarLayout),
            self.lookup_failure
                .update(message.clone(), config, clock, &self.state)
                .map(WindowMenuBarSwitchMessage::LookupFailure),
        ])
    }
}

impl PanelNode for WindowMenuBarSwitch {
    type Message = WindowMenuBarSwitchMessage;
    type FromParent<'parent> = &'parent FocusedMenuBar;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, WindowMenuBarSwitchMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, from_parent))
                    .value(Row::new())
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            DrawPlacement::Handle(Engagement::default()),
                            from_parent,
                            (),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        from_parent,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => row![self.icon_view(config, from_parent)]
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: WindowMenuBarSwitchMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<WindowMenuBarSwitchMessage> {
        match message {
            WindowMenuBarSwitchMessage::MenuBarUse(message) => self
                .menu_bar_use
                .update(message, config, clock, &self.state)
                .map(WindowMenuBarSwitchMessage::MenuBarUse),
            WindowMenuBarSwitchMessage::MenuBarLayout(message) => self
                .menu_bar_layout
                .update(message, config, clock, &self.state)
                .map(WindowMenuBarSwitchMessage::MenuBarLayout),
            WindowMenuBarSwitchMessage::LookupFailure(message) => self
                .lookup_failure
                .update(message, config, clock, &self.state)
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
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
