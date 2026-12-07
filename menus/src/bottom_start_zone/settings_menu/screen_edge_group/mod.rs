use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::HoverCard;

use crate::group_indicators::node_tree::CardedNode;

mod screen_edge_node;
pub mod sqlite_screen_edge_shadow;

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Task;
use sottomano_compositor_model::compositor_styling_model::{
    EdgeShadowLook, EdgeShadowShape, EdgeShadowTint, EdgeShadowVisibility,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};
use sottomano_toml_config::{Config, theme::palette::Palette};

use self::sqlite_screen_edge_shadow::StoredScreenEdgeShadow;
use crate::{
    bottom_start_zone::settings_menu::{
        setting_slider_row::{SettingSliderRow, SliderRowMessage},
        setting_switch_row::{SettingSwitchRow, SwitchRowFromParent, SwitchRowMessage},
    },
    group_indicators::{
        node_tree::{
            DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelNode,
        },
        slider_control::{ControlMessage, SliderControl},
        toggle_control::{SwitchPosition, SwitchPresses},
    },
};

const PERCENT_PER_UNIT: f32 = 100.0;
const EDGE_SHADOW_NAME: &str = "Screen edge shadow";

#[derive(Debug, Clone)]
pub enum ScreenEdgeMessage {
    EdgeShadow(SwitchRowMessage),
    EdgeShadowOpacity(SliderRowMessage),
    EdgeShadowReach(SliderRowMessage),
    Adopted(StoredScreenEdgeShadow),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ScreenEdgeMessage {
    fn from(message: NodeStateMessage) -> Self {
        ScreenEdgeMessage::State(message)
    }
}

impl From<EdgeShadowVisibility> for SwitchPosition {
    fn from(visibility: EdgeShadowVisibility) -> Self {
        match visibility {
            EdgeShadowVisibility::Shown => SwitchPosition::On,
            EdgeShadowVisibility::Hidden => SwitchPosition::Off,
        }
    }
}

pub struct ScreenEdgeGroup {
    pub visibility: EdgeShadowVisibility,
    pub edge_shadow: SettingSwitchRow<EdgeShadowVisibility>,
    pub edge_shadow_opacity: SettingSliderRow,
    pub edge_shadow_reach: SettingSliderRow,
    pub state: GroupState,
}

impl Default for ScreenEdgeGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::ScreenEdge,
        ));
        let slider_row = |slider: SliderControl| SettingSliderRow {
            state: IndicatorState::from(state.row_key(NodeName::Named(slider.name.clone()))),
            slider,
        };
        let opacity_percent_range = EdgeShadowShape::OPACITY_RANGE.start() * PERCENT_PER_UNIT
            ..=EdgeShadowShape::OPACITY_RANGE.end() * PERCENT_PER_UNIT;
        let mut screen_edge_group = Self {
            visibility: EdgeShadowVisibility::default(),
            edge_shadow: SettingSwitchRow {
                name: EDGE_SHADOW_NAME,
                glyph: |_| Phosphor::SelectionBackground(Weight::Regular),
                presses: SwitchPresses {
                    turning_on: "show a shadow along the screen edge behind the panels",
                    turning_off: "hide the screen edge shadow",
                },
                state: IndicatorState::from(state.row_key(NodeName::fixed(EDGE_SHADOW_NAME))),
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
            state,
        };
        screen_edge_group.adopt_stored(StoredScreenEdgeShadow::default());
        screen_edge_group
    }
}

impl ScreenEdgeGroup {
    pub fn load() -> Task<ScreenEdgeMessage> {
        Task::perform(
            sqlite_screen_edge_shadow::load(),
            ScreenEdgeMessage::Adopted,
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
    pub fn edge_shadow_look(&self, palette: &Palette) -> EdgeShadowLook {
        let background = palette.background.to_rgba8();
        EdgeShadowLook {
            visibility: self.visibility,
            shape: self.edge_shadow_shape(),
            tint: EdgeShadowTint {
                red: background.r,
                green: background.g,
                blue: background.b,
            },
        }
    }

    #[must_use]
    pub fn stored_shadow(&self) -> StoredScreenEdgeShadow {
        StoredScreenEdgeShadow {
            visibility: self.visibility,
            shape: self.edge_shadow_shape(),
        }
    }

    fn adopt_stored(&mut self, stored: StoredScreenEdgeShadow) {
        self.visibility = stored.visibility;
        self.edge_shadow_opacity
            .slider
            .update(ControlMessage::Sample(
                stored.shape.opacity * PERCENT_PER_UNIT,
            ));
        self.edge_shadow_reach
            .slider
            .update(ControlMessage::Sample(stored.shape.reach_px));
    }

    fn persisted_stored(&self) -> NodeAction<ScreenEdgeMessage> {
        NodeAction::Run(logged_failure_task(
            "screen edge shadow: save".to_owned(),
            sqlite_screen_edge_shadow::save(self.stored_shadow()),
        ))
    }

    fn persist_committed(
        &self,
        value: f32,
        lift: fn(SliderRowMessage) -> ScreenEdgeMessage,
    ) -> NodeAction<ScreenEdgeMessage> {
        NodeAction::Run(
            Task::future(sqlite_screen_edge_shadow::save(self.stored_shadow())).map(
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
        vec![
            self.edge_shadow.state.menu_item(
                self.edge_shadow
                    .view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: self.visibility,
                        },
                        &self.state,
                    )
                    .map(ScreenEdgeMessage::EdgeShadow),
                &self.state,
            ),
            self.edge_shadow_opacity.state.menu_item(
                self.edge_shadow_opacity
                    .view(config, clock, place, (), &self.state)
                    .map(ScreenEdgeMessage::EdgeShadowOpacity),
                &self.state,
            ),
            self.edge_shadow_reach.state.menu_item(
                self.edge_shadow_reach
                    .view(config, clock, place, (), &self.state)
                    .map(ScreenEdgeMessage::EdgeShadowReach),
                &self.state,
            ),
        ]
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ScreenEdgeMessage> {
        NodeAction::Batch(vec![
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
        ])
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
                SwitchRowFromParent {
                    setting: self.visibility,
                },
                &self.state,
            )),
            name if *name == self.edge_shadow_opacity.name() => Some(
                self.edge_shadow_opacity
                    .hover_card(config, clock, (), &self.state),
            ),
            name if *name == self.edge_shadow_reach.name() => Some(
                self.edge_shadow_reach
                    .hover_card(config, clock, (), &self.state),
            ),
            _ => None,
        }
    }
}
