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
pub enum TooltipsMessage {
    Appearance(AppearanceMessage),
    Indicator(KeyedChildEvent<LayerIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

pub struct TooltipsGroup {
    pub indicators: BTreeMap<LayerIndicatorKey, Box<dyn IndicatorNode<TooltipsGroup>>>,
    pub state: GroupState,
}

impl Default for TooltipsGroup {
    fn default() -> Self {
        let state = GroupState::default();
        Self {
            indicators: layer_indicators::<TooltipsGroup>(|_layer| Presence::Listed),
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for TooltipsGroup {
    type ChildKey = LayerIndicatorKey;
    type Child = dyn IndicatorNode<TooltipsGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = &'parent LayerAppearanceControls;
    type Message = TooltipsMessage;

    fn child_keys(&self) -> impl Iterator<Item = LayerIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for TooltipsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Tooltips.title())
    }
}

impl GroupNode for TooltipsGroup {
    type Parent = SettingsMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(
        &'node self,
        input: SettingsInput<'node>,
    ) -> &'node LayerAppearanceControls {
        &input.parent_state.shell_settings.tooltips
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ChatCenteredText(Weight::Regular).into()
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
    ) -> Subscription<TooltipsMessage> {
        Subscription::none()
    }

    fn update(
        &mut self,
        group_key: &SettingsGroupKey,
        message: TooltipsMessage,
        _input: SettingsInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<TooltipsMessage> {
        match message {
            TooltipsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            TooltipsMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            _ => NodeAction::None,
        }
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.state.liveness()
    }
}

impl From<KeyedGroupMessage<SettingsGroupKey, TooltipsMessage>> for SettingsMenuMessage {
    fn from(keyed: KeyedGroupMessage<SettingsGroupKey, TooltipsMessage>) -> Self {
        SettingsMenuMessage::Tooltips(keyed.message)
    }
}

impl TryFrom<SettingsMenuMessage> for TooltipsMessage {
    type Error = SettingsMenuMessage;

    fn try_from(message: SettingsMenuMessage) -> Result<Self, SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::Tooltips(message) => Ok(message),
            other => Err(other),
        }
    }
}
