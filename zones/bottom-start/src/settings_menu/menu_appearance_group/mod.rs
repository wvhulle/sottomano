use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures,
        NodeStateMessage, Presence, group_state_changed, indicator_state_changed,
        panel_node::PanelNode,
    },
    layer_appearance_controls::{
        AppearanceMessage, LayerAppearanceControls, layer_indicators::layer_indicators,
    },
    setting_indicators::SettingMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::layer_appearance_indicators::LayerIndicatorKey,
    menu_handles::menu_group_keys::SettingsGroupKey,
};
use sottomano_toml_config::Config;

use crate::settings_menu::{SettingsInput, SettingsMenu, menu_routing::SettingsMenuMessage};
#[derive(Debug, Clone)]
pub enum MenuAppearanceMessage {
    Appearance(AppearanceMessage),
    Indicator(KeyedChildEvent<LayerIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

pub struct MenuAppearanceGroup {
    pub indicators: BTreeMap<LayerIndicatorKey, Box<dyn IndicatorNode<MenuAppearanceGroup>>>,
    pub state: GroupState,
}

impl Default for MenuAppearanceGroup {
    fn default() -> Self {
        let state = GroupState::default();
        Self {
            indicators: layer_indicators::<MenuAppearanceGroup>(|_layer| Presence::Listed),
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

impl GroupNode for MenuAppearanceGroup {
    type Parent = SettingsMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(
        &'node self,
        input: SettingsInput<'node>,
    ) -> &'node LayerAppearanceControls {
        &input.parent_state.shell_settings.menus
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ListDashes(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: SettingsInput<'node>,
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

    fn subscription(
        &self,
        _input: SettingsInput<'_>,
        _config: &Config,
    ) -> Subscription<MenuAppearanceMessage> {
        Subscription::none()
    }

    fn update(
        &mut self,
        group_key: &SettingsGroupKey,
        message: MenuAppearanceMessage,
        _input: SettingsInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<MenuAppearanceMessage> {
        match message {
            MenuAppearanceMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            MenuAppearanceMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            _ => NodeAction::None,
        }
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.state.liveness()
    }
}

impl From<KeyedGroupMessage<SettingsGroupKey, MenuAppearanceMessage>> for SettingsMenuMessage {
    fn from(keyed: KeyedGroupMessage<SettingsGroupKey, MenuAppearanceMessage>) -> Self {
        SettingsMenuMessage::Menus(keyed.message)
    }
}

impl TryFrom<SettingsMenuMessage> for MenuAppearanceMessage {
    type Error = SettingsMenuMessage;

    fn try_from(message: SettingsMenuMessage) -> Result<Self, SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::Menus(message) => Ok(message),
            other => Err(other),
        }
    }
}
