use std::{fmt::Display, hash::Hash};

use corredo::popovers::{ControlledValue, MenuItem, MenuRow, MenuRowContent, MenuRowLayout};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_key::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_toml_config::Config;

use super::{
    CardOffer, ChildEvent, DrawPlacement, GroupState, KeyedChildEvent, NodeGestures,
    NodeStateMessage, PanelItem, PinState, Presence,
    child_nodes::{ChildEntry, ChildNodes},
    panel_node::PanelNode,
};

pub struct GroupHeadline<'node, Message> {
    pub title: String,
    pub icon: Element<'node, Message>,
    pub value: HeadlineValue<'node, Message>,
    pub gestures: NodeGestures<'node, Message>,
}

pub enum HeadlineValue<'node, Message> {
    Absent,
    Shown(Element<'node, Message>),
}

fn child_event<ChildMessage: 'static>(
    value: ControlledValue<'_, ChildMessage>,
) -> ControlledValue<'_, ChildEvent<ChildMessage>> {
    match value {
        ControlledValue::Absent => ControlledValue::Absent,
        ControlledValue::Uncontrolled(reading) => {
            ControlledValue::Uncontrolled(reading.map(ChildEvent::Node))
        }
        ControlledValue::Controlled { reading, control } => ControlledValue::Controlled {
            reading: reading.map(ChildEvent::Node),
            control: control.map(ChildEvent::Node),
        },
    }
}

impl<Group> ChildEntry<Group>
where
    Group: PanelNode + 'static,
    Group::ChildKey: Hash + Display + Send + Sync + 'static,
    Group::ChildMessage: Clone + Send,
    Group::Message: Clone
        + Send
        + From<NodeStateMessage>
        + From<KeyedChildEvent<Group::ChildKey, Group::ChildMessage>>,
{
    fn menu_item<'node>(
        &'node self,
        key: Group::ChildKey,
        input: Group::ChildInput<'node>,
        group_state: &'node GroupState,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> MenuItem<'node, Group::Message> {
        let indicator = self.state.indicator();
        let row = MenuRow::new(
            MenuRowContent::new(self.node.to_string())
                .glyph(
                    self.node
                        .icon(input, indicator, config, clock)
                        .map(ChildEvent::Node),
                )
                .controlled_value(child_event(
                    self.node.value(input, indicator, config, clock),
                ))
                .toggles(self.state.toggles(config, group_state)),
        );
        let gestures = self.node.gestures(input, config).map(ChildEvent::Node);
        let row = if gestures.gestures.is_empty() {
            row
        } else {
            gestures.menu_row(row)
        };
        indicator.menu_item(
            row.view(layout, menu_metrics(config)).map(move |event| {
                Group::Message::from(KeyedChildEvent {
                    key: key.clone(),
                    event,
                })
            }),
            group_state,
        )
    }

    fn pinned_item<'node>(
        &'node self,
        key: Group::ChildKey,
        input: Group::ChildInput<'node>,
        group_state: &'node GroupState,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Group::Message> {
        let indicator = self.state.indicator();
        PanelItem::new(
            self.node
                .pinned_view(input, indicator, config, clock)
                .map(ChildEvent::Node),
        )
        .pressed_by(self.node.gestures(input, config).map(ChildEvent::Node))
        .view(indicator, group_state, config)
        .map(move |event| {
            Group::Message::from(KeyedChildEvent {
                key: key.clone(),
                event,
            })
        })
    }

    #[must_use]
    pub fn hover_card<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        let sections = self.node.sections(input, config, clock);
        let gestures = self.node.gestures(input, config);
        if sections.is_empty() && gestures.gestures.is_empty() {
            CardOffer::NoCard
        } else {
            CardOffer::Card(gestures.hover_card(sections))
        }
    }
}

impl<Group> ChildNodes<Group>
where
    Group: PanelNode + 'static,
    Group::ChildKey: Hash + Display + Send + Sync + 'static,
    Group::ChildMessage: Clone + Send,
    Group::Message: Clone
        + Send
        + From<NodeStateMessage>
        + From<KeyedChildEvent<Group::ChildKey, Group::ChildMessage>>,
{
    pub fn menu_rows<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        group_state: &'node GroupState,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, Group::Message>> {
        self.chosen_menu_rows(
            self.entries.keys().cloned(),
            input,
            group_state,
            config,
            clock,
            layout,
        )
        .collect()
    }

    pub fn chosen_menu_rows<'node>(
        &'node self,
        chosen_keys: impl IntoIterator<Item = Group::ChildKey>,
        input: Group::ChildInput<'node>,
        group_state: &'node GroupState,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> impl Iterator<Item = MenuItem<'node, Group::Message>> {
        chosen_keys
            .into_iter()
            .map(|key| (self.entries.get(&key), key))
            .filter_map(move |(entry, key)| {
                let entry = entry?;
                (entry.node.presence(input, clock) == Presence::Listed)
                    .then(|| entry.menu_item(key, input, group_state, config, clock, layout))
            })
    }

    pub fn pinned_items<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        group_state: &'node GroupState,
        config: &'node Config,
        clock: Clock,
    ) -> impl Iterator<Item = Element<'node, Group::Message>> {
        self.entries
            .iter()
            .filter(move |(_key, entry)| {
                entry.node.presence(input, clock) == Presence::Listed
                    && entry.state.indicator().effective_pin(group_state) == PinState::Pinned
            })
            .map(move |(key, entry)| {
                entry.pinned_item(key.clone(), input, group_state, config, clock)
            })
    }

    pub fn group_view<'node>(
        &'node self,
        headline: GroupHeadline<'node, Group::Message>,
        input: Group::ChildInput<'node>,
        group_state: &'node GroupState,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, Group::Message> {
        let GroupHeadline {
            title,
            icon,
            value,
            gestures,
        } = headline;
        match placement {
            DrawPlacement::GroupRow(layout) | DrawPlacement::IndicatorRow(layout) => {
                let content = MenuRowContent::new(title)
                    .glyph(icon)
                    .toggles(group_state.toggles(config, self.toasting_states()));
                let row = MenuRow::new(match value {
                    HeadlineValue::Absent => content,
                    HeadlineValue::Shown(value) => content.value(value),
                });
                let row = if gestures.gestures.is_empty() {
                    row
                } else {
                    gestures.menu_row(row)
                };
                row.view(layout, menu_metrics(config))
            }
            DrawPlacement::PanelItem => Row::with_children(
                (group_state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(headline_handle(icon, value, config))
                            .pressed_by(gestures)
                            .group_view(group_state, config)
                    })
                    .into_iter()
                    .chain(self.pinned_items(input, group_state, config, clock)),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) if gestures.gestures.is_empty() => {
                headline_handle(icon, value, config)
            }
            DrawPlacement::Handle(_) => gestures.panel_item(headline_handle(icon, value, config)),
        }
    }

    pub fn named_card<'node>(
        &'node self,
        row_name: &NodeName,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        let row_text = row_name.to_string();
        match self
            .entries
            .iter()
            .find(|(key, _entry)| key.to_string() == row_text)
        {
            Some((_key, entry)) => entry.hover_card(input, config, clock),
            None => CardOffer::NoCard,
        }
    }

    pub fn icon<'node>(
        &'node self,
        key: Group::ChildKey,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Group::Message> {
        let entry = &self[key.clone()];
        entry
            .node
            .icon(input, entry.state.indicator(), config, clock)
            .map(move |message| {
                Group::Message::from(KeyedChildEvent {
                    key: key.clone(),
                    event: ChildEvent::Node(message),
                })
            })
    }

    pub fn value<'node>(
        &'node self,
        key: Group::ChildKey,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> HeadlineValue<'node, Group::Message> {
        let entry = &self[key.clone()];
        HeadlineValue::Shown(
            child_event(
                entry
                    .node
                    .value(input, entry.state.indicator(), config, clock),
            )
            .joined(config.theme.spacing.item_gap)
            .map(move |event| {
                Group::Message::from(KeyedChildEvent {
                    key: key.clone(),
                    event,
                })
            }),
        )
    }
}

fn headline_handle<'node, Message: 'node>(
    icon: Element<'node, Message>,
    value: HeadlineValue<'node, Message>,
    config: &Config,
) -> Element<'node, Message> {
    match value {
        HeadlineValue::Absent => icon,
        HeadlineValue::Shown(value) => row![icon, value]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
    }
}
