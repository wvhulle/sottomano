use sottomano_panel_nodes::group_indicators::node_tree::CardedNode;
use sottomano_surfaces::hover_cards::hover_card_body::shown_hover_card::HoverCard;

mod edge_layer_rows;
mod screen_edge_node;
mod sqlite_edge_layers;

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Task;
use sottomano_compositor_model::compositor_styling_model::{
    EdgeShadowLook, EdgeShadowShape, EdgeShadowTint, EdgeShadowVisibility,
};
use sottomano_panel_nodes::{
    edge_layer_behaviour::EdgeLayerBehaviours,
    group_indicators::{
        node_tree::{
            DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelNode,
        },
        slider_control::{ControlMessage, SliderControl},
        toggle_control::SwitchPresses,
    },
    setting_rows::{
        SettingOrigin,
        setting_slider_row::{SettingSliderRow, SliderRowMessage},
        setting_switch_row::{SettingSwitchRow, SwitchRowFromParent, SwitchRowMessage},
    },
};
use sottomano_shell_themes::{
    shell_appearance::{PanelContrast, ScreenEdgeShadow},
    shell_themes::ShellTheme,
    theme_overrides::EdgeShadowOverrides,
    theme_store,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};
use sottomano_toml_config::{
    Config,
    screen_edges::{PerEdge, Position},
    theme::palette::Palette,
};

use self::edge_layer_rows::{EdgeLayerMessage, EdgeLayerRows};

const PERCENT_PER_UNIT: f32 = 100.0;
const EDGE_SHADOW_NAME: &str = "Screen edge shadow";

#[derive(Debug, Clone)]
pub enum ScreenEdgeMessage {
    EdgeShadow(SwitchRowMessage),
    EdgeShadowOpacity(SliderRowMessage),
    EdgeShadowReach(SliderRowMessage),
    ThemeShadowChanged {
        theme: ShellTheme,
        theme_shadow: ScreenEdgeShadow,
    },
    OverridesAdopted(EdgeShadowOverrides),
    EdgeLayer {
        position: Position,
        message: EdgeLayerMessage,
    },
    EdgeLayersLoaded(EdgeLayerBehaviours),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ScreenEdgeMessage {
    fn from(message: NodeStateMessage) -> Self {
        ScreenEdgeMessage::State(message)
    }
}

pub struct ScreenEdgeGroup {
    pub theme: ShellTheme,
    pub theme_shadow: ScreenEdgeShadow,
    pub overrides: EdgeShadowOverrides,
    pub edge_shadow: SettingSwitchRow<EdgeShadowVisibility>,
    pub edge_shadow_opacity: SettingSliderRow,
    pub edge_shadow_reach: SettingSliderRow,
    pub edge_layers: EdgeLayerBehaviours,
    pub edge_layer_rows: PerEdge<EdgeLayerRows>,
    pub state: GroupState,
}

impl Default for ScreenEdgeGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::ScreenEdge,
        ));
        let slider_row = |slider: SliderControl| SettingSliderRow {
            state: IndicatorState::from(state.row_key(&NodeName::Named(slider.name.clone()))),
            slider,
        };
        let opacity_percent_range = EdgeShadowShape::OPACITY_RANGE.start() * PERCENT_PER_UNIT
            ..=EdgeShadowShape::OPACITY_RANGE.end() * PERCENT_PER_UNIT;
        let mut screen_edge_group = Self {
            theme: ShellTheme::default(),
            theme_shadow: ScreenEdgeShadow::default(),
            overrides: EdgeShadowOverrides::default(),
            edge_shadow: SettingSwitchRow {
                name: EDGE_SHADOW_NAME,
                glyph: |_| Phosphor::SelectionBackground(Weight::Regular),
                presses: SwitchPresses {
                    turning_on: "show a shadow along the screen edge behind the panels",
                    turning_off: "hide the screen edge shadow",
                },
                state: IndicatorState::from(state.row_key(&NodeName::fixed(EDGE_SHADOW_NAME))),
            },
            edge_shadow_opacity: slider_row(
                SliderControl::new(
                    "Edge shadow opacity",
                    opacity_percent_range,
                    Phosphor::CircleHalf(Weight::Regular),
                )
                .icon_only()
                .readout(|value, _| format!("{} %", value.round())),
            ),
            edge_shadow_reach: slider_row(
                SliderControl::new(
                    "Edge shadow reach",
                    EdgeShadowShape::REACH_RANGE_PX,
                    Phosphor::ArrowsOutLineVertical(Weight::Regular),
                )
                .icon_only()
                .readout(|value, _| format!("{} px", value.round())),
            ),
            edge_layers: EdgeLayerBehaviours::default(),
            edge_layer_rows: PerEdge::built_per_edge(|position| {
                EdgeLayerRows::new(position, &state)
            }),
            state,
        };
        screen_edge_group.resample_sliders();
        screen_edge_group
    }
}

impl ScreenEdgeGroup {
    pub fn load() -> Task<ScreenEdgeMessage> {
        Task::perform(
            sqlite_edge_layers::load(),
            ScreenEdgeMessage::EdgeLayersLoaded,
        )
    }

    #[must_use]
    pub fn edge_shadow_shape(&self) -> EdgeShadowShape {
        EdgeShadowShape {
            opacity: self
                .edge_shadow_opacity
                .slider
                .expanding_slider
                .synced_value
                .shown_value()
                / PERCENT_PER_UNIT,
            reach_px: self
                .edge_shadow_reach
                .slider
                .expanding_slider
                .synced_value
                .shown_value(),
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
            visibility: self.visibility(),
            shape: self.edge_shadow_shape(),
            tint: EdgeShadowTint {
                red: shadow_color.r,
                green: shadow_color.g,
                blue: shadow_color.b,
            },
        }
    }

    #[must_use]
    pub fn visibility(&self) -> EdgeShadowVisibility {
        self.overrides
            .visibility
            .resolved(self.theme_shadow.visibility)
    }

    #[must_use]
    pub fn screen_edge_shadow(&self) -> ScreenEdgeShadow {
        ScreenEdgeShadow {
            visibility: self.visibility(),
            shape: self.edge_shadow_shape(),
        }
    }

    fn resample_sliders(&mut self) {
        let resolved = self.overrides.applied_to(self.theme_shadow);
        self.edge_shadow_opacity
            .slider
            .update(ControlMessage::Sample(
                resolved.shape.opacity * PERCENT_PER_UNIT,
            ));
        self.edge_shadow_reach
            .slider
            .update(ControlMessage::Sample(resolved.shape.reach_px));
    }

    fn persisted_overrides(&mut self) -> NodeAction<ScreenEdgeMessage> {
        self.resample_sliders();
        NodeAction::Run(logged_failure_task(
            "screen edge shadow overrides: save".to_owned(),
            theme_store::save_edge_shadow_overrides(self.overrides),
        ))
    }

    fn edge_shadow_input(&self) -> SwitchRowFromParent<EdgeShadowVisibility> {
        SwitchRowFromParent {
            setting: self.visibility(),
            origin: SettingOrigin::themed(
                self.theme,
                self.overrides.visibility,
                self.theme_shadow.visibility,
            ),
        }
    }

    fn opacity_origin(&self) -> SettingOrigin<f32> {
        SettingOrigin::themed(
            self.theme,
            self.overrides.opacity,
            self.theme_shadow.shape.opacity * PERCENT_PER_UNIT,
        )
    }

    fn reach_origin(&self) -> SettingOrigin<f32> {
        SettingOrigin::themed(
            self.theme,
            self.overrides.reach_px,
            self.theme_shadow.shape.reach_px,
        )
    }

    fn persist_committed(
        &self,
        value: f32,
        lift: fn(SliderRowMessage) -> ScreenEdgeMessage,
    ) -> NodeAction<ScreenEdgeMessage> {
        NodeAction::Run(
            Task::future(theme_store::save_edge_shadow_overrides(self.overrides)).map(
                move |store_outcome| {
                    lift(SliderRowMessage::Control(ControlMessage::persisted(
                        value,
                        store_outcome,
                    )))
                },
            ),
        )
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ScreenEdgeMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        let edge_layer_items = self.edge_layer_rows.iter().flat_map(|rows| {
            rows.rows_view(
                *self.edge_layers.edge(rows.position),
                config,
                clock,
                layout,
                &self.state,
            )
        });
        [
            self.edge_shadow.state.menu_item(
                self.edge_shadow
                    .view(config, clock, place, self.edge_shadow_input(), &self.state)
                    .map(ScreenEdgeMessage::EdgeShadow),
                &self.state,
            ),
            self.edge_shadow_opacity.state.menu_item(
                self.edge_shadow_opacity
                    .view(config, clock, place, self.opacity_origin(), &self.state)
                    .map(ScreenEdgeMessage::EdgeShadowOpacity),
                &self.state,
            ),
            self.edge_shadow_reach.state.menu_item(
                self.edge_shadow_reach
                    .view(config, clock, place, self.reach_origin(), &self.state)
                    .map(ScreenEdgeMessage::EdgeShadowReach),
                &self.state,
            ),
        ]
        .into_iter()
        .chain(edge_layer_items)
        .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ScreenEdgeMessage> {
        NodeAction::Batch(
            [
                self.edge_shadow
                    .update(
                        SwitchRowMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(ScreenEdgeMessage::EdgeShadow),
                self.edge_shadow_opacity
                    .update(
                        SliderRowMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(ScreenEdgeMessage::EdgeShadowOpacity),
                self.edge_shadow_reach
                    .update(
                        SliderRowMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(ScreenEdgeMessage::EdgeShadowReach),
            ]
            .into_iter()
            .chain(self.edge_layer_rows.iter_mut().map(|rows| {
                let position = rows.position;
                rows.forward_state(message, config, clock, &self.state)
                    .map(move |message| ScreenEdgeMessage::EdgeLayer { position, message })
            }))
            .collect(),
        )
    }
}

impl ScreenEdgeGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::ScreenEdge.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        match row {
            name if *name == self.edge_shadow.name() => Some(self.edge_shadow.hover_card(
                config,
                clock,
                self.edge_shadow_input(),
                &self.state,
            )),
            name if *name == self.edge_shadow_opacity.name() => {
                Some(self.edge_shadow_opacity.hover_card(
                    config,
                    clock,
                    self.opacity_origin(),
                    &self.state,
                ))
            }
            name if *name == self.edge_shadow_reach.name() => Some(
                self.edge_shadow_reach
                    .hover_card(config, clock, self.reach_origin(), &self.state),
            ),
            _ => self.edge_layer_rows.iter().find_map(|rows| {
                rows.card(
                    *self.edge_layers.edge(rows.position),
                    config,
                    clock,
                    row,
                    &self.state,
                )
            }),
        }
    }
}
