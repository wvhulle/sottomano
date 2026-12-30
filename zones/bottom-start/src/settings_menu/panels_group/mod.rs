use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
            IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures,
            NodeStateMessage, Presence, group_state_changed, indicator_state_changed,
            panel_node::PanelNode,
        },
        toggle_control::{SwitchPosition, SwitchPresses},
    },
    layer_appearance_controls::{
        AppearanceMessage, LayerAppearanceControls, layer_indicators::layer_indicators,
    },
    setting_indicators::{
        SettingMessage,
        setting_switch::{SettingSwitch, SwitchReading},
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::panels_indicators::PanelsIndicatorKey,
    menu_handles::menu_group_keys::SettingsGroupKey,
};
use sottomano_toml_config::Config;

use crate::settings_menu::{SettingsInput, SettingsMenu, menu_routing::SettingsMenuMessage};
pub mod panel_settings;
mod panels_update;

use sottomano_panel_nodes::{
    panel_layout::GroupCollapsing,
    setting_indicators::{
        SettingOrigin,
        setting_slider::{SettingSlider, SliderReading},
    },
};
use sottomano_shell_themes::{
    shell_appearance::{PanelContrast, PanelFraming},
    theme_overrides::PanelFramingOverrides,
};

use self::panel_settings::{PanelFramingControls, PanelSettings};

#[derive(Debug, Clone)]
pub enum PanelsMessage {
    Appearance(AppearanceMessage),
    CollapsingLoaded(GroupCollapsing),
    ThemeFramingChanged {
        theme_framing: PanelFraming,
        theme_contrast: PanelContrast,
    },
    FramingOverridesAdopted(PanelFramingOverrides),
    Indicator(KeyedChildEvent<PanelsIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct PanelsInput<'parent> {
    pub layer: &'parent LayerAppearanceControls,
    pub framing_controls: &'parent PanelFramingControls,
}

impl<'parent> From<PanelsInput<'parent>> for &'parent LayerAppearanceControls {
    fn from(input: PanelsInput<'parent>) -> Self {
        input.layer
    }
}

pub struct PanelsGroup {
    pub indicators: BTreeMap<PanelsIndicatorKey, Box<dyn IndicatorNode<PanelsGroup>>>,
    pub state: GroupState,
}

impl Default for PanelsGroup {
    fn default() -> Self {
        let state = GroupState::default();
        let default_settings = PanelSettings::default();
        let mut indicators = layer_indicators::<PanelsGroup>(|_input| Presence::Listed);
        let group_indicators: [(PanelsIndicatorKey, Box<dyn IndicatorNode<PanelsGroup>>); 3] = [
            (
                PanelsIndicatorKey::FloatOffset,
                Box::new(
                    SettingSlider::<PanelsGroup>::new(
                        PanelsIndicatorKey::FloatOffset.title(),
                        &default_settings.framing_controls.float_offset,
                        |_node, input| {
                            let framing_controls = input.framing_controls;
                            SliderReading {
                                slider: &framing_controls.float_offset,
                                origin: SettingOrigin::themed(
                                    input.layer.theme,
                                    framing_controls.framing_overrides.float_offset_px,
                                    framing_controls.theme_framing.float_offset_px,
                                ),
                            }
                        },
                    )
                    .resettable(),
                ),
            ),
            (
                PanelsIndicatorKey::DisconnectedGroups,
                Box::new(
                    SettingSwitch::<PanelsGroup>::new(
                        PanelsIndicatorKey::DisconnectedGroups.title(),
                        |_position| Phosphor::Pill(Weight::Regular),
                        SwitchPresses {
                            turning_on: "draw each group in its own frame",
                            turning_off: "join the groups into one panel",
                        },
                        |input| {
                            let framing_controls = input.framing_controls;
                            SwitchReading::themed(
                                input.layer.theme,
                                framing_controls.framing_overrides.group_framing,
                                framing_controls.theme_framing.group_framing,
                            )
                        },
                    )
                    .resettable(),
                ),
            ),
            (
                PanelsIndicatorKey::StayExpanded,
                Box::new(SettingSwitch::<PanelsGroup>::new(
                    PanelsIndicatorKey::StayExpanded.title(),
                    |_position| Phosphor::PushPin(Weight::Regular),
                    SwitchPresses {
                        turning_on: "keep groups open until their handle is clicked",
                        turning_off: "collapse groups when another window takes focus",
                    },
                    |input| {
                        SwitchReading::from(SwitchPosition::from(
                            input.framing_controls.group_collapsing,
                        ))
                    },
                )),
            ),
        ];
        indicators.extend(group_indicators);
        Self { indicators, state }
    }
}

impl From<KeyedChildEvent<PanelsIndicatorKey, SettingMessage>> for PanelsMessage {
    fn from(event: KeyedChildEvent<PanelsIndicatorKey, SettingMessage>) -> Self {
        PanelsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for PanelsMessage {
    fn from(message: NodeStateMessage) -> Self {
        PanelsMessage::State(message)
    }
}

impl Index<PanelsIndicatorKey> for PanelsGroup {
    type Output = dyn IndicatorNode<PanelsGroup>;

    fn index(&self, key: PanelsIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for PanelsGroup {
    type ChildKey = PanelsIndicatorKey;
    type Child = dyn IndicatorNode<PanelsGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = PanelsInput<'parent>;
    type Message = PanelsMessage;

    fn child_keys(&self) -> impl Iterator<Item = PanelsIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for PanelsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Panels.title())
    }
}

impl GroupNode for PanelsGroup {
    type Parent = SettingsMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: SettingsInput<'node>) -> PanelsInput<'node> {
        PanelsInput {
            layer: &input.parent_state.shell_settings.panels.layer,
            framing_controls: &input.parent_state.shell_settings.panels.framing_controls,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Rows(Weight::Regular).into()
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
    ) -> Subscription<PanelsMessage> {
        Subscription::none()
    }

    fn update(
        &mut self,
        group_key: &SettingsGroupKey,
        message: PanelsMessage,
        _input: SettingsInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<PanelsMessage> {
        match message {
            PanelsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            PanelsMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            _ => NodeAction::None,
        }
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.state.liveness()
    }
}

impl From<KeyedGroupMessage<SettingsGroupKey, PanelsMessage>> for SettingsMenuMessage {
    fn from(keyed: KeyedGroupMessage<SettingsGroupKey, PanelsMessage>) -> Self {
        SettingsMenuMessage::Panels(keyed.message)
    }
}

impl TryFrom<SettingsMenuMessage> for PanelsMessage {
    type Error = SettingsMenuMessage;

    fn try_from(message: SettingsMenuMessage) -> Result<Self, SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::Panels(message) => Ok(message),
            other => Err(other),
        }
    }
}
