use std::hash::Hash;

use corredo::popovers::{ControlledValue, MenuItem, MenuRow, MenuRowContent, MenuRowLayout};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_keys::child_identity::ChildIdentity,
    node_paths::{IndicatorPath, PlacedChild, group_paths::GroupPath},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_toml_config::Config;

use super::{
    CardOffer, ChildEvent, DrawPlacement, GroupState, IndicatorNode, KeyedChildEvent, NodeGestures,
    NodeStateMessage, PanelItem, PinState, ToastingState, panel_node::PanelNode,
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

impl<'node, Message: From<NodeStateMessage> + Clone + Send + 'static>
    GroupHeadline<'node, Message>
{
    pub fn view<'states>(
        self,
        group_path: &GroupPath,
        group_state: &GroupState,
        toasting_states: impl Iterator<Item = &'states ToastingState>,
        pinned_indicators: impl Iterator<Item = Element<'node, Message>>,
        config: &Config,
        placement: DrawPlacement,
    ) -> Element<'node, Message> {
        let Self {
            title,
            icon,
            value,
            gestures,
        } = self;
        match placement {
            DrawPlacement::GroupRow(layout) | DrawPlacement::IndicatorRow(layout) => {
                let content = MenuRowContent::new(title)
                    .glyph(icon)
                    .toggles(group_state.toggles(group_path, config, toasting_states));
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
                            .group_view(group_path, group_state, config)
                    })
                    .into_iter()
                    .chain(pinned_indicators),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) if gestures.gestures.is_empty() => {
                headline_handle(icon, value, config)
            }
            DrawPlacement::Handle(_) => gestures.panel_item(headline_handle(icon, value, config)),
        }
    }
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

impl<Group> dyn IndicatorNode<Group>
where
    Group: PanelNode + 'static,
    Group::ChildKey: Hash + ChildIdentity + Send + Sync + 'static,
    Group::ChildMessage: Clone + Send,
    Group::Message: Clone
        + Send
        + From<NodeStateMessage>
        + From<KeyedChildEvent<Group::ChildKey, Group::ChildMessage>>,
{
    pub(super) fn menu_item<'node, GroupKey: Clone>(
        &'node self,
        key: Group::ChildKey,
        input: Group::ChildInput<'node>,
        group_key: &GroupKey,
        group_state: &'node GroupState,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> MenuItem<'node, Group::Message>
    where
        IndicatorPath: From<PlacedChild<GroupKey, Group::ChildKey>>,
    {
        let indicator = self.state().indicator();
        let indicator_path = IndicatorPath::placed(group_key, &key);
        let row = MenuRow::new(
            MenuRowContent::new(self.to_string())
                .glyph(self.icon(input, config, clock).map(ChildEvent::Node))
                .controlled_value(child_event(self.value(input, config, clock)))
                .toggles(self.state().toggles(&indicator_path, config, group_state)),
        );
        let gestures = self.gestures(input, config).map(ChildEvent::Node);
        let row = if gestures.gestures.is_empty() {
            row
        } else {
            gestures.menu_row(row)
        };
        indicator.menu_item(
            &indicator_path,
            row.view(layout, menu_metrics(config)).map(move |event| {
                Group::Message::from(KeyedChildEvent {
                    key: key.clone(),
                    event,
                })
            }),
            group_state,
        )
    }

    pub(super) fn pinned_item<'node, GroupKey: Clone>(
        &'node self,
        key: Group::ChildKey,
        input: Group::ChildInput<'node>,
        group_key: &GroupKey,
        group_state: &'node GroupState,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Group::Message>
    where
        IndicatorPath: From<PlacedChild<GroupKey, Group::ChildKey>>,
    {
        let indicator = self.state().indicator();
        let indicator_path = IndicatorPath::placed(group_key, &key);
        PanelItem::new(self.pinned_view(input, config, clock).map(ChildEvent::Node))
            .pressed_by(self.gestures(input, config).map(ChildEvent::Node))
            .view(&indicator_path, indicator, group_state, config)
            .map(move |event| {
                Group::Message::from(KeyedChildEvent {
                    key: key.clone(),
                    event,
                })
            })
    }

    pub fn headline_icon<'node>(
        &'node self,
        key: Group::ChildKey,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Group::Message> {
        self.icon(input, config, clock).map(move |message| {
            Group::Message::from(KeyedChildEvent {
                key: key.clone(),
                event: ChildEvent::Node(message),
            })
        })
    }

    pub fn headline_value<'node>(
        &'node self,
        key: Group::ChildKey,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> HeadlineValue<'node, Group::Message> {
        HeadlineValue::Shown(
            child_event(self.value(input, config, clock))
                .joined(config.theme.spacing.item_gap)
                .map(move |event| {
                    Group::Message::from(KeyedChildEvent {
                        key: key.clone(),
                        event,
                    })
                }),
        )
    }

    #[must_use]
    pub fn hover_card<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        let sections = self.sections(input, config, clock);
        let gestures = self.gestures(input, config);
        if sections.is_empty() && gestures.gestures.is_empty() {
            CardOffer::NoCard
        } else {
            CardOffer::Card(gestures.hover_card(sections))
        }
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
