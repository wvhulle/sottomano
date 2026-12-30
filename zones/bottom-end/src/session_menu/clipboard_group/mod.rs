use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures, NodeStateMessage,
    group_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::clipboard_indicators::ClipboardIndicatorKey,
    menu_handles::menu_group_keys::SessionGroupKey,
};
use sottomano_toml_config::Config;

use self::current_clipboard::{CurrentClipboard, CurrentClipboardMessage};
use crate::session_menu::{SessionInput, SessionMenu, menu_routing::SessionMenuMessage};

mod copied_content_preview;
pub mod current_clipboard;

pub struct ClipboardGroup {
    pub indicators: BTreeMap<ClipboardIndicatorKey, Box<dyn IndicatorNode<ClipboardGroup>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum ClipboardMessage {
    Indicator(KeyedChildEvent<ClipboardIndicatorKey, CurrentClipboardMessage>),
    State(NodeStateMessage),
}

impl Default for ClipboardGroup {
    fn default() -> Self {
        let state = GroupState::default();
        Self {
            indicators: {
                let indicators: [(
                    ClipboardIndicatorKey,
                    Box<dyn IndicatorNode<ClipboardGroup>>,
                ); 1] = [(
                    ClipboardIndicatorKey::CurrentClipboard,
                    Box::new(CurrentClipboard::default()),
                )];
                BTreeMap::from(indicators)
            },
            state,
        }
    }
}

impl From<KeyedChildEvent<ClipboardIndicatorKey, CurrentClipboardMessage>> for ClipboardMessage {
    fn from(event: KeyedChildEvent<ClipboardIndicatorKey, CurrentClipboardMessage>) -> Self {
        ClipboardMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for ClipboardMessage {
    fn from(message: NodeStateMessage) -> Self {
        ClipboardMessage::State(message)
    }
}

impl Index<ClipboardIndicatorKey> for ClipboardGroup {
    type Output = dyn IndicatorNode<ClipboardGroup>;

    fn index(&self, key: ClipboardIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for ClipboardGroup {
    type ChildKey = ClipboardIndicatorKey;
    type Child = dyn IndicatorNode<ClipboardGroup>;
    type ChildMessage = CurrentClipboardMessage;
    type ChildInput<'parent> = ();
    type Message = ClipboardMessage;

    fn child_keys(&self) -> impl Iterator<Item = ClipboardIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for ClipboardGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Clipboard.title())
    }
}

impl GroupNode for ClipboardGroup {
    type Parent = SessionMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, _input: SessionInput<'node>) {}

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Clipboard(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: SessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &SessionGroupKey,
        message: ClipboardMessage,
        _input: SessionInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClipboardMessage> {
        match message {
            ClipboardMessage::Indicator(KeyedChildEvent { key, event }) => Self::update_indicator(
                &mut self.indicators,
                KeyedChildEvent { key, event },
                (),
                group_key,
                &self.state,
                config,
                clock,
            ),
            ClipboardMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: SessionInput<'_>,
        config: &Config,
    ) -> Subscription<ClipboardMessage> {
        self.indicator_subscriptions((), &self.state, config)
    }
}

impl From<KeyedGroupMessage<SessionGroupKey, ClipboardMessage>> for SessionMenuMessage {
    fn from(keyed: KeyedGroupMessage<SessionGroupKey, ClipboardMessage>) -> Self {
        SessionMenuMessage::Clipboard(keyed.message)
    }
}

impl TryFrom<SessionMenuMessage> for ClipboardMessage {
    type Error = SessionMenuMessage;

    fn try_from(message: SessionMenuMessage) -> Result<Self, SessionMenuMessage> {
        match message {
            SessionMenuMessage::Clipboard(message) => Ok(message),
            other => Err(other),
        }
    }
}
