use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::clipboard_indicators::ClipboardIndicatorKey,
};
use sottomano_toml_config::Config;

use self::current_clipboard::{CurrentClipboard, CurrentClipboardMessage};

mod copied_content_preview;
pub mod current_clipboard;

pub struct ClipboardGroup {
    pub indicators: ChildNodes<ClipboardGroup>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum ClipboardMessage {
    Indicator(KeyedChildEvent<ClipboardIndicatorKey, CurrentClipboardMessage>),
    State(NodeStateMessage),
}

impl Default for ClipboardGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Clipboard));
        Self {
            indicators: ChildNodes::default().quiet(
                &state,
                ClipboardIndicatorKey::CurrentClipboard,
                CurrentClipboard::default(),
            ),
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
        &self.indicators[key]
    }
}

impl PanelNode for ClipboardGroup {
    type ChildKey = ClipboardIndicatorKey;
    type Child = dyn IndicatorNode<ClipboardGroup>;
    type ChildMessage = CurrentClipboardMessage;
    type ChildInput<'parent> = ();
    type Message = ClipboardMessage;

    fn child_keys(&self) -> impl Iterator<Item = ClipboardIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for ClipboardGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Clipboard.title())
    }
}

impl ClipboardGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ClipboardMessage>> {
        self.indicators
            .menu_rows((), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, ClipboardMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Clipboard(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            (),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators.named_card(row, (), config, clock)
    }

    pub fn update(
        &mut self,
        message: ClipboardMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClipboardMessage> {
        match message {
            ClipboardMessage::Indicator(KeyedChildEvent { key, event }) => {
                self.indicators
                    .update(key, event, (), &self.state, config, clock)
            }
            ClipboardMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<ClipboardMessage> {
        self.indicators.subscription((), &self.state, config)
    }
}
