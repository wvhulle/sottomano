use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Task};
use sottomano_compositor_model::compositor_styling_model::{EdgeShadowLook, EdgeShadowTint};
use sottomano_panel_nodes::{
    edge_layer_behaviour::EdgeLayerBehaviours,
    group_indicators::{
        node_tree::{
            CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
            IndicatorNode, KeyedChildEvent, NodeGestures, NodeStateMessage, panel_node::PanelNode,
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
    shell_appearance::{PanelContrast, ScreenEdgeShadow},
    shell_themes::ShellTheme,
    theme_overrides::EdgeShadowOverrides,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    edge_resting_form::EdgeRestingForm,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::screen_edge_indicators::{EdgeLayerSetting, ScreenEdgeIndicatorKey},
};
use sottomano_toml_config::{Config, screen_edges::Position, theme::palette::Palette};

use self::{
    edge_shadow_controls::EdgeShadowControls, resting_form_choice::RestingFormChoice,
    window_overlap_switch::window_overlap_switch,
};

pub mod edge_shadow_controls;
mod resting_form_choice;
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
    pub shadow_controls: EdgeShadowControls,
    pub edge_layers: EdgeLayerBehaviours,
    pub indicators: ChildNodes<ScreenEdgeGroup>,
    pub state: GroupState,
}

impl Default for ScreenEdgeGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::ScreenEdge));
        let shadow_indicators = ChildNodes::default()
            .quiet(
                &state,
                ScreenEdgeIndicatorKey::EdgeShadow,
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
            )
            .quiet(
                &state,
                ScreenEdgeIndicatorKey::EdgeShadowOpacity,
                SettingSlider::<ScreenEdgeGroup>::new(
                    ScreenEdgeIndicatorKey::EdgeShadowOpacity.title(),
                    |_node, input| {
                        let shadow_controls = input.shadow_controls;
                        SliderReading {
                            slider: &shadow_controls.opacity,
                            origin: SettingOrigin::themed(
                                shadow_controls.theme,
                                shadow_controls.overrides.opacity,
                                shadow_controls.theme_shadow.shape.opacity * PERCENT_PER_UNIT,
                            ),
                        }
                    },
                )
                .resettable(),
            )
            .quiet(
                &state,
                ScreenEdgeIndicatorKey::EdgeShadowReach,
                SettingSlider::<ScreenEdgeGroup>::new(
                    ScreenEdgeIndicatorKey::EdgeShadowReach.title(),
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
            );
        let indicators = [Position::Top, Position::Bottom, Position::Left]
            .into_iter()
            .fold(shadow_indicators, |indicators, edge| {
                [
                    EdgeRestingForm::Shown,
                    EdgeRestingForm::Compact,
                    EdgeRestingForm::Hidden,
                ]
                .into_iter()
                .fold(indicators, |indicators, resting_form| {
                    let key = ScreenEdgeIndicatorKey::EdgeLayer {
                        edge,
                        setting: EdgeLayerSetting::RestingForm(resting_form),
                    };
                    indicators.quiet(
                        &state,
                        key,
                        RestingFormChoice::new(key.title(), edge, resting_form),
                    )
                })
                .quiet(
                    &state,
                    ScreenEdgeIndicatorKey::EdgeLayer {
                        edge,
                        setting: EdgeLayerSetting::WindowOverlap,
                    },
                    window_overlap_switch(edge),
                )
            });
        Self {
            shadow_controls: EdgeShadowControls::default(),
            edge_layers: EdgeLayerBehaviours::default(),
            indicators,
            state,
        }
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
        &self.indicators[key]
    }
}

impl PanelNode for ScreenEdgeGroup {
    type ChildKey = ScreenEdgeIndicatorKey;
    type Child = dyn IndicatorNode<ScreenEdgeGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = ScreenEdgeInput<'parent>;
    type Message = ScreenEdgeMessage;

    fn child_keys(&self) -> impl Iterator<Item = ScreenEdgeIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for ScreenEdgeGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::ScreenEdge.title())
    }
}

impl ScreenEdgeGroup {
    pub fn load() -> Task<ScreenEdgeMessage> {
        Task::perform(
            sqlite_edge_layers::load(),
            ScreenEdgeMessage::EdgeLayersLoaded,
        )
    }

    const fn input(&self) -> ScreenEdgeInput<'_> {
        ScreenEdgeInput {
            shadow_controls: &self.shadow_controls,
            edge_layers: &self.edge_layers,
        }
    }

    #[must_use]
    pub fn edge_shadow_look(&self, palette: &Palette, contrast: PanelContrast) -> EdgeShadowLook {
        let shadow_color = match contrast {
            PanelContrast::Regular => palette.background,
            PanelContrast::Inverted => palette.text,
        }
        .to_rgba8();
        EdgeShadowLook {
            visibility: self.shadow_controls.visibility(),
            shape: self.shadow_controls.shape(),
            tint: EdgeShadowTint {
                red: shadow_color.r,
                green: shadow_color.g,
                blue: shadow_color.b,
            },
        }
    }

    #[must_use]
    pub fn screen_edge_shadow(&self) -> ScreenEdgeShadow {
        ScreenEdgeShadow {
            visibility: self.shadow_controls.visibility(),
            shape: self.shadow_controls.shape(),
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ScreenEdgeMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, ScreenEdgeMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::SquareHalfBottom(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            self.input(),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators.named_card(row, self.input(), config, clock)
    }
}
