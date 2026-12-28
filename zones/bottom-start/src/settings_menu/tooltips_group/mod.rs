use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeOpening, NodeStateMessage,
        Presence, panel_node::PanelNode,
    },
    layer_appearance_controls::{
        AppearanceMessage, LayerAppearanceControls, layer_indicators::layer_indicators,
    },
    setting_indicators::SettingMessage,
};
use sottomano_shell_themes::layer_appearance::ShellLayer;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::layer_appearance_indicators::LayerIndicatorKey,
};
use sottomano_toml_config::Config;
#[derive(Debug, Clone)]
pub enum TooltipsMessage {
    Appearance(AppearanceMessage),
    Indicator(KeyedChildEvent<LayerIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

pub struct TooltipsGroup {
    pub layer: LayerAppearanceControls,
    pub indicators: ChildNodes<TooltipsGroup>,
    pub state: GroupState,
}

impl Default for TooltipsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Tooltips));
        Self {
            layer: LayerAppearanceControls::from(ShellLayer::Tooltips),
            indicators: layer_indicators::<TooltipsGroup>(&state, |_layer| Presence::Listed),
            state,
        }
    }
}

impl From<KeyedChildEvent<LayerIndicatorKey, SettingMessage>> for TooltipsMessage {
    fn from(event: KeyedChildEvent<LayerIndicatorKey, SettingMessage>) -> Self {
        TooltipsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for TooltipsMessage {
    fn from(message: NodeStateMessage) -> Self {
        TooltipsMessage::State(message)
    }
}

impl Index<LayerIndicatorKey> for TooltipsGroup {
    type Output = dyn IndicatorNode<TooltipsGroup>;

    fn index(&self, key: LayerIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for TooltipsGroup {
    type ChildKey = LayerIndicatorKey;
    type Child = dyn IndicatorNode<TooltipsGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = &'parent LayerAppearanceControls;
    type Message = TooltipsMessage;

    fn child_keys(&self) -> impl Iterator<Item = LayerIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for TooltipsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Tooltips.title())
    }
}

impl TooltipsGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, TooltipsMessage>> {
        self.indicators
            .menu_rows(&self.layer, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, TooltipsMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::ChatCenteredText(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            &self.layer,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators.named_card(row, &self.layer, config, clock)
    }

    pub fn update(&mut self, message: TooltipsMessage) -> NodeAction<TooltipsMessage> {
        match message {
            TooltipsMessage::Appearance(message) => {
                self.layer.adopt(message);
                NodeAction::None
            }
            TooltipsMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(message) => self
                    .layer
                    .update(key, message)
                    .map(TooltipsMessage::Indicator),
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            TooltipsMessage::State(message) => {
                let changed = self.indicators.state_changed(message, &mut self.state);
                if self.state.opening() == NodeOpening::Closed {
                    self.layer.close();
                }
                changed
            }
        }
    }
}
