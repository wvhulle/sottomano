use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::MenuRowLayout, theming::text_color};
use sottomano_shell_themes::layer_appearance::ShellLayer;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::layer_appearance_indicators::LayerIndicatorKey,
    menu_handles::{menu_group_keys::MenuSettingsGroupKey, node_key::NodeKey},
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::node_tree::{
        CascadeGroup, ChildEvent, GroupHeadline, GroupState, HeadlineValue, IndicatorNode,
        KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, Presence, group_state_changed,
        indicator_state_changed, panel_node::PanelNode,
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
    pub indicators: BTreeMap<LayerIndicatorKey, Box<dyn IndicatorNode<MenuAppearanceGroup>>>,
    pub state: GroupState,
}

impl Default for MenuAppearanceGroup {
    fn default() -> Self {
        Self {
            layer: LayerAppearanceControls::from(ShellLayer::Menus),
            indicators: layer_indicators::<MenuAppearanceGroup>(|_layer| Presence::Listed),
            state: GroupState::default(),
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for MenuAppearanceGroup {
    type ChildKey = LayerIndicatorKey;
    type Child = dyn IndicatorNode<MenuAppearanceGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = &'parent LayerAppearanceControls;
    type Message = MenuAppearanceMessage;

    fn child_keys(&self) -> impl Iterator<Item = LayerIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for MenuAppearanceGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Menus.title())
    }
}

impl MenuAppearanceGroup {
    #[must_use]
    pub fn cascade_group<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> CascadeGroup<'node, MenuAppearanceMessage> {
        self.indicator_cascade(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::ListDashes(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            self.child_keys().collect(),
            &self.layer,
            &MenuSettingsGroupKey::Appearance,
            &self.state,
            config,
            clock,
            layout,
            open_submenus,
        )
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
                ChildEvent::State(message) => indicator_state_changed(
                    &mut self.indicators,
                    key,
                    message,
                    &MenuSettingsGroupKey::Appearance,
                    &self.state,
                ),
            },
            MenuAppearanceMessage::State(message) => group_state_changed(
                &mut self.indicators,
                message,
                &MenuSettingsGroupKey::Appearance,
                &mut self.state,
            ),
        }
    }
}
