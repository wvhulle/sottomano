use std::{iter::once, rc::Rc};

use corredo::{
    engagement::Engagement,
    orientation::Axis,
    panel_button::panel_button,
    popovers::{
        MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout, NestedMenuOpenTrigger,
        submenu_header_emphasis,
    },
    transitions::{ExpansionState, expand_transition, reveal},
};
use iced::{
    Alignment, Element, Padding,
    widget::{Row, Space, container, mouse_area},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    desktop_panels::panel_screen_edge::panel_edge,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        CardHeader, Gesture, HoverTarget, IndicatorKey, MouseGesture, PanelPinOrigin, PressAction,
        hover_card_body::hover_card_source_delivery::{AlertWatch, HoverCard},
        hoverable,
    },
    shell_theme::{
        engaged_looks::glyph_looks,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_toml_config::{Config, screen_edges::Position, severity::Severity};

use super::{
    DynGroup, DynIndicator, ErasedNode, IconPlace, NodeKey, NodeOpening,
    erased_nodes::Presence,
    indicator::{ValuePlace, ValueView},
};
use crate::{
    group_indicators::{
        group_events::{GroupEvent, HandleScrollForwarding, IndicatorGroupExpansionMessage},
        indicator_controls::IndicatorPinning,
        indicator_group_interaction::IndicatorGroupInteraction,
    },
    group_menus::{
        group_menu_state::{GroupMenuMessage, GroupMenuPin, NodeStates, family_topic},
        menu_rows::group_menu_entries::{PinState, bell_toggle, empty_toggle_slot, pin_toggle},
    },
};

struct TargetedIndicator<'model> {
    hover_target: HoverTarget,
    indicator: Box<dyn DynIndicator<'model> + 'model>,
}

pub struct ListedIndicator<'model> {
    pub key: IndicatorKey,
    pub indicator: Box<dyn DynIndicator<'model> + 'model>,
}

impl<'model> dyn DynGroup<'model> + 'model {
    #[must_use]
    pub fn listed_indicators(
        &self,
        config: &'model Config,
        clock: Clock,
    ) -> Vec<ListedIndicator<'model>> {
        self.indicator_children(config, clock)
            .into_iter()
            .filter(|listed| listed.indicator.presence() == Presence::Listed)
            .collect()
    }

    pub fn indicator_children(
        &self,
        config: &'model Config,
        clock: Clock,
    ) -> Vec<ListedIndicator<'model>> {
        let group_key = NodeKey::Group(self.identity());
        self.children(config, clock)
            .into_iter()
            .filter_map(|child| {
                let NodeKey::Row(key) = child.key(&group_key) else {
                    return None;
                };
                match child {
                    ErasedNode::Indicator(indicator) => Some(ListedIndicator { key, indicator }),
                    ErasedNode::Group(_) | ErasedNode::Section(_) | ErasedNode::Source(_) => None,
                }
            })
            .collect()
    }

    #[must_use]
    pub fn panel_pin(&self, node_states: &NodeStates) -> PanelPinOrigin {
        let identity = self.identity();
        node_states.panel_pin(family_topic(identity.family), GroupMenuPin::Group(identity))
    }

    fn handle_toggle_gesture(
        &self,
        expansion_state: ExpansionState,
    ) -> Gesture<IndicatorGroupInteraction> {
        let does = match expansion_state {
            ExpansionState::Expanded => "collapse the group",
            ExpansionState::Collapsed => "expand the group",
        };
        Gesture::new(
            MouseGesture::LeftClick,
            does,
            IndicatorGroupInteraction::GroupMenus(GroupMenuMessage::Expansion {
                group: self.identity(),
                expansion: IndicatorGroupExpansionMessage::Toggle,
            }),
        )
    }

    fn handle_actions(
        &self,
        headline: &(dyn DynIndicator<'model> + 'model),
        expansion_state: ExpansionState,
        config: &'model Config,
    ) -> Vec<PressAction> {
        let face_actions = headline.press_actions(config);
        let expansion_action = PressAction::from(&self.handle_toggle_gesture(expansion_state));
        let scroll_action = match self.scroll() {
            HandleScrollForwarding::Forwarded(scroll_gesture) => {
                Some(PressAction::from(&scroll_gesture))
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

    pub fn handle_card(
        &self,
        header: CardHeader,
        config: &'model Config,
        node_states: &NodeStates,
        clock: Clock,
    ) -> Option<HoverCard> {
        let headline = self.headline();
        let gestures = self.handle_actions(
            headline.as_ref(),
            node_states.expansions.state_of(&self.identity()),
            config,
        );
        let headline_key = IndicatorKey {
            group: self.identity(),
            name: (&headline.name()).into(),
        };
        let watch = node_states.watch_of(&headline_key, headline.as_ref(), config);
        headline.card(gestures, header, headline_key, watch, config, clock)
    }

    pub fn menu_header(
        &self,
        config: &'model Config,
        node_states: &NodeStates,
        row_layout: MenuRowLayout,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let identity = self.identity();
        let emphasis = match node_states.opening(&NodeKey::Group(identity.clone())) {
            NodeOpening::Opened if self.listed_indicators(config, clock).is_empty() => {
                MenuRowEmphasis::Unavailable
            }
            NodeOpening::Opened => {
                submenu_header_emphasis(node_states.presentation.layout, ExpansionState::Expanded)
            }
            NodeOpening::Closed => MenuRowEmphasis::Plain,
        };
        let pin_state = match self.panel_pin(node_states) {
            PanelPinOrigin::Pinned(_) => PinState::Pinned,
            PanelPinOrigin::Unpinned => PinState::Unpinned,
        };
        let alerting_watches = self.alerting_watch(config, node_states, clock);
        let icon_size_px = config.theme.font.icon_size_px;
        let group_watch = if alerting_watches.contains(&AlertWatch::Unwatched) {
            AlertWatch::Unwatched
        } else {
            AlertWatch::Watched
        };
        let bell_slot = if alerting_watches.is_empty() {
            empty_toggle_slot(icon_size_px)
        } else {
            bell_toggle(
                GroupMenuPin::Group(identity.clone()),
                group_watch,
                emphasis,
                icon_size_px,
            )
        };
        let headline = self.headline();
        let look = headline.face(config, clock).status_look;
        let group_icon = self.icon(config);
        let value = match headline.value_view(config, ValuePlace::MenuRow, clock) {
            ValueView::Shown(value) | ValueView::Whole(value) => value,
            ValueView::Empty => Space::new().into(),
        };
        MenuRow::new(
            MenuRowContent::new(self.name().to_string())
                .icon(move |engagement| {
                    group_icon.placed_view(config, look, IconPlace::MenuRow(engagement))
                })
                .value(value)
                .toggles([
                    bell_slot,
                    pin_toggle(
                        GroupMenuPin::Group(identity),
                        pin_state,
                        emphasis,
                        icon_size_px,
                    ),
                ]),
        )
        .view(row_layout, menu_metrics(config))
    }

    pub fn panel_view(
        &self,
        config: &'model Config,
        node_states: &NodeStates,
        panel_position: Position,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let panel_pin = self.panel_pin(node_states);
        if let PanelPinOrigin::Pinned(_) = panel_pin {
            return self.pinned_view(panel_pin, config, node_states, panel_position, clock);
        }
        let topic = family_topic(self.identity().family);
        Row::with_children(
            self.listed_indicators(config, clock)
                .into_iter()
                .filter(|listed| {
                    matches!(
                        listed.indicator.pinning(config),
                        IndicatorPinning::ForcedByConfig { .. }
                    ) || node_states.panel_pin(topic, GroupMenuPin::Item(listed.key.clone()))
                        != PanelPinOrigin::Unpinned
                })
                .map(|listed| {
                    let hover_target =
                        listed
                            .indicator
                            .hover_target(listed.key.clone(), config, node_states);
                    listed
                        .indicator
                        .panel_view(hover_target, config, panel_position, clock)
                }),
        )
        .spacing(config.theme.spacing.item_gap)
        .into()
    }

    fn handle_hover_target(&self, panel_pin: PanelPinOrigin) -> HoverTarget {
        match panel_pin {
            PanelPinOrigin::Pinned(panel_pin) => HoverTarget::PinnedOnPanel(panel_pin),
            PanelPinOrigin::Unpinned => HoverTarget::Node(NodeKey::Group(self.identity())),
        }
    }

    fn pinned_view(
        &self,
        panel_pin: PanelPinOrigin,
        config: &'model Config,
        node_states: &NodeStates,
        panel_position: Position,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let listed = self.listed_indicators(config, clock);
        let handle_target = self.handle_hover_target(panel_pin);
        if listed.is_empty() {
            return self.nothing_listed_handle(handle_target, config, panel_position, clock);
        }
        let expansion_state = node_states.expansions.state_of(&self.identity());
        let toggle = GroupEvent::Interaction(self.handle_toggle_gesture(expansion_state).handler);
        let headline = self.headline();
        let group_icon = self.icon(config);
        let scroll_forwarding = self.scroll();
        let look = headline.face(config, clock).status_look;
        let targeted_rows: Vec<TargetedIndicator<'model>> = listed
            .into_iter()
            .map(|row| TargetedIndicator {
                hover_target: row.indicator.hover_target(row.key, config, node_states),
                indicator: row.indicator,
            })
            .collect();
        let expansion_duration = config.indicator_group_layout.expansion_duration;
        expand_transition(
            expansion_state,
            expansion_duration,
            move |reveal_fraction| {
                let handle = hoverable(
                    NestedMenuOpenTrigger::Hover,
                    panel_button(
                        |engagement| {
                            headline.handle_view(
                                &group_icon,
                                look,
                                config,
                                reveal_fraction,
                                engagement,
                                clock,
                            )
                        },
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
                    .extend((reveal_fraction > 0.0).then(|| {
                        reveal(
                            container(
                                Row::with_children(targeted_rows.iter().map(|row| {
                                    row.indicator.panel_view(
                                        row.hover_target.clone(),
                                        config,
                                        panel_position,
                                        clock,
                                    )
                                }))
                                .spacing(config.theme.spacing.item_gap)
                                .align_y(Alignment::Center),
                            )
                            .padding(Padding::ZERO.left(config.theme.spacing.item_gap)),
                            reveal_fraction,
                            Axis::Horizontal,
                        )
                        .into()
                    }))
                    .into()
            },
        )
    }

    fn nothing_listed_handle(
        &self,
        handle_target: HoverTarget,
        config: &'model Config,
        panel_position: Position,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let headline = self.headline();
        let group_icon = self.icon(config);
        let marker_looks = glyph_looks(
            Phosphor::Empty(Weight::Regular).into(),
            StatusLook {
                severity: Severity::Quiet,
                ..StatusLook::default()
            },
            config.theme.font.icon_size_px,
        );
        let dimmed_look = StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        };
        let dimmed_handle = |engagement: Engagement| -> Element<'model, GroupEvent> {
            Row::with_children([
                headline.handle_view(&group_icon, dimmed_look, config, 0.0, engagement, clock),
                marker_looks(engagement),
            ])
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into()
        };
        hoverable(
            NestedMenuOpenTrigger::Hover,
            panel_button(dimmed_handle, panel_edge(panel_position)).into(),
            handle_target,
            GroupEvent::from,
        )
    }
}
