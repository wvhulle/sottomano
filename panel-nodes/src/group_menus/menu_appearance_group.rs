use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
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

use crate::{
    group_indicators::node_tree::{
        CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, Presence,
        panel_node::PanelNode,
    },
    layer_appearance_controls::{
        AppearanceMessage, LayerAppearanceControls, layer_indicators::layer_indicators,
    },
    setting_indicators::SettingMessage,
};

#[derive(Debug, Clone)]
pub enum MenuAppearanceMessage {
    Appearance(AppearanceMessage),
    Indicator(KeyedChildEvent<LayerIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

pub struct MenuAppearanceGroup {
    pub layer: LayerAppearanceControls,
    pub indicators: ChildNodes<MenuAppearanceGroup>,
    pub state: GroupState,
}

impl Default for MenuAppearanceGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Menus));
        Self {
            layer: LayerAppearanceControls::from(ShellLayer::Menus),
            indicators: layer_indicators::<MenuAppearanceGroup>(&state, |_layer| Presence::Listed),
            state,
        }
    }
}

impl From<KeyedChildEvent<LayerIndicatorKey, SettingMessage>> for MenuAppearanceMessage {
    fn from(event: KeyedChildEvent<LayerIndicatorKey, SettingMessage>) -> Self {
        MenuAppearanceMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for MenuAppearanceMessage {
    fn from(message: NodeStateMessage) -> Self {
        MenuAppearanceMessage::State(message)
    }
}

impl Index<LayerIndicatorKey> for MenuAppearanceGroup {
    type Output = dyn IndicatorNode<MenuAppearanceGroup>;

    fn index(&self, key: LayerIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for MenuAppearanceGroup {
    type ChildKey = LayerIndicatorKey;
    type Child = dyn IndicatorNode<MenuAppearanceGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = &'parent LayerAppearanceControls;
    type Message = MenuAppearanceMessage;

    fn child_keys(&self) -> impl Iterator<Item = LayerIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for MenuAppearanceGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Menus.title())
    }
}

impl MenuAppearanceGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, MenuAppearanceMessage>> {
        self.indicators
            .menu_rows(&self.layer, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, MenuAppearanceMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::ListDashes(Weight::Regular))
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

    pub fn update(&mut self, message: MenuAppearanceMessage) -> NodeAction<MenuAppearanceMessage> {
        match message {
            MenuAppearanceMessage::Appearance(message) => {
                self.layer.adopt(message);
                NodeAction::None
            }
            MenuAppearanceMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(message) => self
                    .layer
                    .update(key, message)
                    .map(MenuAppearanceMessage::Indicator),
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            MenuAppearanceMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
