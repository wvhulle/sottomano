use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::{
    edge_layer_behaviour::EdgeLayerBehaviours,
    group_indicators::{
        node_tree::{
            ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
            IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures,
            NodeStateMessage, group_state_changed, indicator_state_changed, panel_node::PanelNode,
        },
        toggle_control::SwitchPresses,
    },
    setting_indicators::{
        SettingMessage, SettingOrigin,
        setting_slider::{SettingSlider, SliderReading},
        setting_switch::{SettingSwitch, SwitchReading},
    },
};
use sottomano_shell_themes::{
    shell_appearance::ScreenEdgeShadow, shell_themes::ShellTheme,
    theme_overrides::EdgeShadowOverrides,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    edge_resting_form::EdgeRestingForm,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::screen_edge_indicators::{EdgeLayerSetting, ScreenEdgeIndicatorKey},
    menu_handles::menu_group_keys::SettingsGroupKey,
};
use sottomano_toml_config::{Config, screen_edges::Position};

use self::{
    edge_shadow_controls::EdgeShadowControls, resting_form_choice::RestingFormChoice,
    window_overlap_switch::window_overlap_switch,
};
use crate::settings_menu::{SettingsInput, SettingsMenu, menu_routing::SettingsMenuMessage};

pub mod edge_shadow_controls;
mod resting_form_choice;
pub mod screen_edge_settings;
mod screen_edge_update;
mod sqlite_edge_layers;
mod window_overlap_switch;

const PERCENT_PER_UNIT: f32 = 100.0;

#[derive(Debug, Clone)]
pub enum ScreenEdgeMessage {
    ThemeShadowChanged {
        theme: ShellTheme,
        theme_shadow: ScreenEdgeShadow,
    },
    OverridesAdopted(EdgeShadowOverrides),
    EdgeLayersLoaded(EdgeLayerBehaviours),
    Indicator(KeyedChildEvent<ScreenEdgeIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct ScreenEdgeInput<'parent> {
    pub shadow_controls: &'parent EdgeShadowControls,
    pub edge_layers: &'parent EdgeLayerBehaviours,
}

pub struct ScreenEdgeGroup {
    pub indicators: BTreeMap<ScreenEdgeIndicatorKey, Box<dyn IndicatorNode<ScreenEdgeGroup>>>,
    pub state: GroupState,
}

impl Default for ScreenEdgeGroup {
    fn default() -> Self {
        let state = GroupState::default();
        let default_controls = EdgeShadowControls::default();
        let mut indicators = {
            let indicators: [(
                ScreenEdgeIndicatorKey,
                Box<dyn IndicatorNode<ScreenEdgeGroup>>,
            ); 3] = [
                (
                    ScreenEdgeIndicatorKey::EdgeShadow,
                    Box::new(
                        SettingSwitch::<ScreenEdgeGroup>::new(
                            ScreenEdgeIndicatorKey::EdgeShadow.title(),
                            |_position| Phosphor::SelectionBackground(Weight::Regular),
                            SwitchPresses {
                                turning_on: "show a shadow along the screen edge behind the panels",
                                turning_off: "hide the screen edge shadow",
                            },
                            |input| {
                                let shadow_controls = input.shadow_controls;
                                SwitchReading::themed(
                                    shadow_controls.theme,
                                    shadow_controls.overrides.visibility,
                                    shadow_controls.theme_shadow.visibility,
                                )
                            },
                        )
                        .resettable(),
                    ),
                ),
                (
                    ScreenEdgeIndicatorKey::EdgeShadowOpacity,
                    Box::new(
                        SettingSlider::<ScreenEdgeGroup>::new(
                            ScreenEdgeIndicatorKey::EdgeShadowOpacity.title(),
                            &default_controls.opacity,
                            |_node, input| {
                                let shadow_controls = input.shadow_controls;
                                SliderReading {
                                    slider: &shadow_controls.opacity,
                                    origin: SettingOrigin::themed(
                                        shadow_controls.theme,
                                        shadow_controls.overrides.opacity,
                                        shadow_controls.theme_shadow.shape.opacity
                                            * PERCENT_PER_UNIT,
                                    ),
                                }
                            },
                        )
                        .resettable(),
                    ),
                ),
                (
                    ScreenEdgeIndicatorKey::EdgeShadowReach,
                    Box::new(
                        SettingSlider::<ScreenEdgeGroup>::new(
                            ScreenEdgeIndicatorKey::EdgeShadowReach.title(),
                            &default_controls.reach_px,
                            |_node, input| {
                                let shadow_controls = input.shadow_controls;
                                SliderReading {
                                    slider: &shadow_controls.reach_px,
                                    origin: SettingOrigin::themed(
                                        shadow_controls.theme,
                                        shadow_controls.overrides.reach_px,
                                        shadow_controls.theme_shadow.shape.reach_px,
                                    ),
                                }
                            },
                        )
                        .resettable(),
                    ),
                ),
            ];
            BTreeMap::from(indicators)
        };
        let edge_indicators = [Position::Top, Position::Bottom, Position::Left]
            .into_iter()
            .flat_map(|edge| {
                let overlap_key = ScreenEdgeIndicatorKey::EdgeLayer {
                    edge,
                    setting: EdgeLayerSetting::WindowOverlap,
                };
                let overlap_switch: Box<dyn IndicatorNode<ScreenEdgeGroup>> =
                    Box::new(window_overlap_switch(edge));
                [
                    EdgeRestingForm::Shown,
                    EdgeRestingForm::Compact,
                    EdgeRestingForm::Hidden,
                ]
                .into_iter()
                .map(move |resting_form| {
                    let key = ScreenEdgeIndicatorKey::EdgeLayer {
                        edge,
                        setting: EdgeLayerSetting::RestingForm(resting_form),
                    };
                    let choice: Box<dyn IndicatorNode<ScreenEdgeGroup>> =
                        Box::new(RestingFormChoice::new(key.title(), edge, resting_form));
                    (key, choice)
                })
                .chain([(overlap_key, overlap_switch)])
            });
        indicators.extend(edge_indicators);
        Self { indicators, state }
    }
}

impl From<KeyedChildEvent<ScreenEdgeIndicatorKey, SettingMessage>> for ScreenEdgeMessage {
    fn from(event: KeyedChildEvent<ScreenEdgeIndicatorKey, SettingMessage>) -> Self {
        ScreenEdgeMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for ScreenEdgeMessage {
    fn from(message: NodeStateMessage) -> Self {
        ScreenEdgeMessage::State(message)
    }
}

impl Index<ScreenEdgeIndicatorKey> for ScreenEdgeGroup {
    type Output = dyn IndicatorNode<ScreenEdgeGroup>;

    fn index(&self, key: ScreenEdgeIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for ScreenEdgeGroup {
    type ChildKey = ScreenEdgeIndicatorKey;
    type Child = dyn IndicatorNode<ScreenEdgeGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = ScreenEdgeInput<'parent>;
    type Message = ScreenEdgeMessage;

    fn child_keys(&self) -> impl Iterator<Item = ScreenEdgeIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for ScreenEdgeGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::ScreenEdge.title())
    }
}

impl GroupNode for ScreenEdgeGroup {
    type Parent = SettingsMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: SettingsInput<'node>) -> ScreenEdgeInput<'node> {
        ScreenEdgeInput {
            shadow_controls: &input
                .parent_state
                .shell_settings
                .screen_edge
                .shadow_controls,
            edge_layers: &input.parent_state.shell_settings.screen_edge.edge_layers,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::SquareHalfBottom(Weight::Regular).into()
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
    ) -> Subscription<ScreenEdgeMessage> {
        Subscription::none()
    }

    fn update(
        &mut self,
        group_key: &SettingsGroupKey,
        message: ScreenEdgeMessage,
        _input: SettingsInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ScreenEdgeMessage> {
        match message {
            ScreenEdgeMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            ScreenEdgeMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            _ => NodeAction::None,
        }
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.state.liveness()
    }
}

impl From<KeyedGroupMessage<SettingsGroupKey, ScreenEdgeMessage>> for SettingsMenuMessage {
    fn from(keyed: KeyedGroupMessage<SettingsGroupKey, ScreenEdgeMessage>) -> Self {
        SettingsMenuMessage::ScreenEdge(keyed.message)
    }
}

impl TryFrom<SettingsMenuMessage> for ScreenEdgeMessage {
    type Error = SettingsMenuMessage;

    fn try_from(message: SettingsMenuMessage) -> Result<Self, SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::ScreenEdge(message) => Ok(message),
            other => Err(other),
        }
    }
}
