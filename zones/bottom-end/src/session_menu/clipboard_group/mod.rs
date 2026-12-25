mod copied_content_preview;
pub mod current_clipboard;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{Alignment, Element, Subscription, widget::Row};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode, PinState,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_toml_config::Config;

use self::current_clipboard::{CURRENT_CLIPBOARD_NAME, CurrentClipboard, CurrentClipboardMessage};

pub struct ClipboardGroup {
    pub current: CurrentClipboard,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum ClipboardMessage {
    Current(CurrentClipboardMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ClipboardMessage {
    fn from(message: NodeStateMessage) -> Self {
        ClipboardMessage::State(message)
    }
}

impl Default for ClipboardGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::Clipboard,
        ));
        Self {
            current: CurrentClipboard {
                selection: LatestSourceValue::default(),
                state: IndicatorState::from(
                    state.row_key(&NodeName::fixed(CURRENT_CLIPBOARD_NAME)),
                ),
            },
            state,
        }
    }
}

impl ClipboardGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Clipboard.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        if *row == self.current.name() {
            Some(self.current.hover_card(config, clock, (), &self.state))
        } else {
            Some(self.gestures(config, ()).hover_card(Vec::new()))
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ClipboardMessage>> {
        vec![
            self.current.state.menu_item(
                self.current
                    .view(
                        config,
                        clock,
                        DrawPlacement::MenuRow(layout),
                        (),
                        &self.state,
                    )
                    .map(ClipboardMessage::Current),
                &self.state,
            ),
        ]
    }
}

impl PanelNode for ClipboardGroup {
    type Message = ClipboardMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ClipboardMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, ClipboardMessage> {
            IconGlyph::from(Phosphor::Clipboard(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .toggles(self.state.toggles(config, [])),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let headline = (self.state.pin == PinState::Pinned)
                    .then(|| PanelItem::new(icon_view(config)).group_view(&self.state, config));
                Row::with_children(
                    headline.into_iter().chain([self
                        .current
                        .view(config, clock, placement, (), &self.state)
                        .map(ClipboardMessage::Current)]),
                )
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => icon_view(config),
        }
    }

    fn update(
        &mut self,
        message: ClipboardMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ClipboardMessage> {
        match message {
            ClipboardMessage::Current(message) => self
                .current
                .update(message, config, clock, &self.state)
                .map(ClipboardMessage::Current),
            ClipboardMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.current
                        .update(
                            CurrentClipboardMessage::State(message),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(ClipboardMessage::Current),
                ])
            }
            ClipboardMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.current
                        .update(
                            CurrentClipboardMessage::State(NodeStateMessage::GroupChanged),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(ClipboardMessage::Current),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<ClipboardMessage> {
        self.current
            .subscription(config, &self.state)
            .map(ClipboardMessage::Current)
    }
}
