use std::{iter::once, rc::Rc};

use corredo::{
    engagement::Engagement,
    orientation::Axis,
    panel_button::panel_button,
    popovers::{MenuRow, MenuRowEmphasis, NestedMenuOpenTrigger, submenu_header_emphasis},
    transitions::{ExpansionState, expand_transition, reveal},
};
use iced::{
    Alignment, Element, Padding,
    widget::{Row, container, mouse_area},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    desktop_panels::panel_screen_edge::panel_edge,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        CardHeader, HoverTarget, PanelPinOrigin, PressAction,
        hover_card_body::hover_card_source_delivery::HoverCard, hoverable,
    },
    indicator_group_identity::IndicatorGroupIdentity,
    menu_handles::node_key::NodeKey,
    shell_theme::{
        engaged_looks::glyph_looks,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_toml_config::{Config, screen_edges::Position, severity::Severity};

use super::{GroupEvent, HandleScrollForwarding, IndicatorGroupHeader};
use crate::{
    group_indicators::panel_node::{BoxedNode, Liveness, NodeAlerts, NodeOpening, NodePlacement},
    group_menus::{
        group_menu_state::{GroupMenuPin, GroupMenuState, family_topic},
        menu_rows::group_menu_entries::{PinState, group_header},
    },
};

fn row_nodes<'view>(children: Vec<BoxedNode<'view>>) -> impl Iterator<Item = BoxedNode<'view>> {
    children
        .into_iter()
        .filter(|child| matches!(child.key(), NodeKey::Row(_)))
}

impl<'view> IndicatorGroupHeader<'view> {
    fn panel_pin(&self, node_states: &GroupMenuState) -> PanelPinOrigin {
        node_states.panel_pin(
            family_topic(self.group_identity.family),
            GroupMenuPin::Group(self.group_identity.clone()),
        )
    }

    #[must_use]
    pub fn node_alerts(&self) -> NodeAlerts {
        NodeAlerts {
            severity: self.headline_indicator.alert_severity(),
            ..NodeAlerts::default()
        }
    }

    #[must_use]
    pub fn node_hover_card(&self, node_states: &GroupMenuState, clock: Clock) -> Option<HoverCard> {
        let header = match self.panel_pin(node_states) {
            PanelPinOrigin::Pinned(pin) => CardHeader::Pinned {
                group_title: self.group_title.clone(),
                pin,
            },
            PanelPinOrigin::Unpinned => CardHeader::Unheaded,
        };
        self.headline_indicator.hover_card_with_gestures(
            clock,
            self.handle_actions(node_states.expansions.state_of(&self.group_identity)),
            header,
        )
    }

    pub(crate) fn handle_actions(&self, expansion_state: ExpansionState) -> Vec<PressAction> {
        let face_actions = self.headline_indicator.press_actions();
        let expansion_action = PressAction::from(&self.handle_toggle_gesture(expansion_state));
        let scroll_action = match &self.scroll_forwarding {
            HandleScrollForwarding::Forwarded(scroll_gesture) => {
                Some(PressAction::from(scroll_gesture))
            }
            HandleScrollForwarding::NotForwarded => None,
        };
        let handle_actions: Vec<PressAction> = once(expansion_action)
            .chain(scroll_action)
            .filter(|handle_action| {
                face_actions
                    .iter()
                    .all(|face_action| face_action.gesture != handle_action.gesture)
            })
            .collect();
        face_actions.into_iter().chain(handle_actions).collect()
    }

    pub fn node_view(
        self,
        children: impl Fn() -> Vec<BoxedNode<'view>> + 'view,
        config: &'view Config,
        node_states: &GroupMenuState,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'view, GroupEvent> {
        let panel_pin = self.panel_pin(node_states);
        let expansion_state = node_states.expansions.state_of(&self.group_identity);
        match placement {
            NodePlacement::OnPanel(panel_position) => match panel_pin {
                PanelPinOrigin::Pinned(_) => self.pinned_group_view(
                    children,
                    expansion_state,
                    panel_pin,
                    config,
                    panel_position,
                    clock,
                ),
                PanelPinOrigin::Unpinned => {
                    let topic = family_topic(self.group_identity.family);
                    Row::with_children(
                        row_nodes(children())
                            .filter(|row| match row.key() {
                                NodeKey::Row(indicator_key) => {
                                    row.liveness() == Liveness::Pinned
                                        || node_states
                                            .panel_pin(topic, GroupMenuPin::Item(indicator_key))
                                            != PanelPinOrigin::Unpinned
                                }
                                NodeKey::Menu(_)
                                | NodeKey::Group(_)
                                | NodeKey::Source { .. }
                                | NodeKey::DbusMenuItem(_)
                                | NodeKey::LauncherSubmenu(_) => false,
                            })
                            .map(|row| row.view(placement, clock)),
                    )
                    .spacing(config.theme.spacing.item_gap)
                    .into()
                }
            },
            NodePlacement::InMenu(row_layout) => {
                let emphasis =
                    match node_states.opening(&NodeKey::Group(self.group_identity.clone())) {
                        NodeOpening::Opened if row_nodes(children()).next().is_none() => {
                            MenuRowEmphasis::Unavailable
                        }
                        NodeOpening::Opened => submenu_header_emphasis(
                            node_states.presentation.layout,
                            ExpansionState::Expanded,
                        ),
                        NodeOpening::Closed => MenuRowEmphasis::Plain,
                    };
                let pin_state = match panel_pin {
                    PanelPinOrigin::Pinned(_) => PinState::Pinned,
                    PanelPinOrigin::Unpinned => PinState::Unpinned,
                };
                MenuRow::new(group_header(
                    &self.group_title,
                    &self.headline_indicator,
                    &self.group_identity,
                    config,
                    clock,
                    emphasis,
                    pin_state,
                ))
                .view(row_layout, menu_metrics(config))
            }
        }
    }

    pub fn pinned_group_view(
        self,
        children: impl Fn() -> Vec<BoxedNode<'view>> + 'view,
        expansion_state: ExpansionState,
        panel_pin: PanelPinOrigin,
        config: &'view Config,
        panel_position: Position,
        clock: Clock,
    ) -> Element<'view, GroupEvent> {
        if row_nodes(children()).next().is_none() {
            return self.nothing_listed_handle(panel_pin, config, panel_position);
        }
        let toggle = GroupEvent::Interaction(self.handle_toggle_gesture(expansion_state).handler);
        let IndicatorGroupHeader {
            group_identity,
            headline_indicator,
            scroll_forwarding,
            ..
        } = self;
        let handle_target = handle_hover_target(panel_pin, &group_identity);
        let expansion_duration = config.indicator_group_layout.expansion_duration;
        expand_transition(expansion_state, expansion_duration, move |reveal| {
            let handle = hoverable(
                NestedMenuOpenTrigger::Hover,
                panel_button(
                    |engagement| headline_indicator.handle_view(config, reveal, engagement),
                    panel_edge(panel_position),
                )
                .opened(expansion_state)
                .on_press(toggle.clone())
                .into(),
                handle_target.clone(),
                GroupEvent::from,
            );
            let handle = match &scroll_forwarding {
                HandleScrollForwarding::Forwarded(scroll_gesture) => {
                    let on_scroll = Rc::clone(&scroll_gesture.handler);
                    mouse_area(handle)
                        .on_scroll(move |delta| GroupEvent::Interaction(on_scroll(delta)))
                        .into()
                }
                HandleScrollForwarding::NotForwarded => handle,
            };
            Row::new()
                .push(handle)
                .extend((reveal > 0.0).then(|| {
                    revealed_content(
                        config,
                        reveal,
                        Row::with_children(
                            row_nodes(children())
                                .map(|row| row.view(NodePlacement::OnPanel(panel_position), clock)),
                        )
                        .spacing(config.theme.spacing.item_gap)
                        .align_y(Alignment::Center)
                        .into(),
                    )
                }))
                .into()
        })
    }

    fn nothing_listed_handle(
        self,
        panel_pin: PanelPinOrigin,
        config: &'view Config,
        panel_position: Position,
    ) -> Element<'view, GroupEvent> {
        let IndicatorGroupHeader {
            group_identity,
            headline_indicator,
            ..
        } = self;
        let dimmed_headline = headline_indicator.with_status_look(StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        });
        let marker_looks = glyph_looks(
            Phosphor::Empty(Weight::Regular).into(),
            StatusLook {
                severity: Severity::Quiet,
                ..StatusLook::default()
            },
            config.theme.font.icon_size_px,
        );
        let dimmed_handle = |engagement: Engagement| {
            Row::with_children([
                dimmed_headline.handle_view(config, 0.0, engagement),
                marker_looks(engagement),
            ])
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
        };
        hoverable(
            NestedMenuOpenTrigger::Hover,
            panel_button(
                |engagement| dimmed_handle(engagement).into(),
                panel_edge(panel_position),
            )
            .into(),
            handle_hover_target(panel_pin, &group_identity),
            GroupEvent::from,
        )
    }
}

fn handle_hover_target(
    panel_pin: PanelPinOrigin,
    group_identity: &IndicatorGroupIdentity,
) -> HoverTarget {
    match panel_pin {
        PanelPinOrigin::Pinned(panel_pin) => HoverTarget::PinnedOnPanel(panel_pin),
        PanelPinOrigin::Unpinned => HoverTarget::Node(NodeKey::Group(group_identity.clone())),
    }
}

fn revealed_content<'view, Message: 'view>(
    config: &Config,
    reveal_fraction: f32,
    content: Element<'view, Message>,
) -> Element<'view, Message> {
    let gap = config.theme.spacing.item_gap;
    reveal(
        container(content).padding(Padding::ZERO.left(gap)),
        reveal_fraction,
        Axis::Horizontal,
    )
    .into()
}
