use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
};

use crate::group_indicators::{
    glyph_headline::GlyphHeadline,
    indicator_drawing::NodeIcon,
    panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
    slider_control::{SliderControl, slider_control_indicator::SliderIndicator},
    toggle_control::ToggleIndicator,
};
pub mod sqlite_screen_edge_shadow;

use iced::Task;
use sottomano_compositor_model::compositor_styling_model::{
    EdgeShadowLook, EdgeShadowShape, EdgeShadowTint, EdgeShadowVisibility,
};
use sottomano_surfaces::{
    background_runtime::background_work::logged_failure_task,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_toml_config::{Config, theme::palette::Palette};

use self::sqlite_screen_edge_shadow::StoredScreenEdgeShadow;
use crate::group_indicators::{
    slider_control::{Action as SliderAction, ControlMessage},
    toggle_control::{IconToggle, SwitchPosition, SwitchPresses},
};

const PERCENT_PER_UNIT: f32 = 100.0;

#[derive(Debug, Clone)]
pub enum ScreenEdgeMessage {
    ToggleEdgeShadow,
    EdgeShadowOpacity(ControlMessage),
    EdgeShadowReach(ControlMessage),
    Adopted(StoredScreenEdgeShadow),
}

impl From<EdgeShadowVisibility> for SwitchPosition {
    fn from(visibility: EdgeShadowVisibility) -> Self {
        match visibility {
            EdgeShadowVisibility::Shown => SwitchPosition::On,
            EdgeShadowVisibility::Hidden => SwitchPosition::Off,
        }
    }
}

fn edge_shadow_toggle(visibility: EdgeShadowVisibility) -> IconToggle {
    IconToggle::new(
        "Screen edge shadow",
        Phosphor::SelectionBackground(Weight::Regular),
        visibility,
        SwitchPresses {
            turning_on: "show a shadow along the screen edge behind the panels",
            turning_off: "hide the screen edge shadow",
        },
    )
}

pub struct ScreenEdgeGroup {
    visibility: EdgeShadowVisibility,
    edge_shadow_opacity: SliderControl,
    edge_shadow_reach: SliderControl,
}

impl Default for ScreenEdgeGroup {
    fn default() -> Self {
        let opacity_percent_range = EdgeShadowShape::OPACITY_RANGE.start() * PERCENT_PER_UNIT
            ..=EdgeShadowShape::OPACITY_RANGE.end() * PERCENT_PER_UNIT;
        let mut screen_edge_group = Self {
            visibility: EdgeShadowVisibility::default(),
            edge_shadow_opacity: SliderControl::new(
                "Edge shadow opacity",
                opacity_percent_range,
                Phosphor::CircleHalf(Weight::Regular),
            )
            .icon_only()
            .readout(|value, _| format!("{} %", value.round())),
            edge_shadow_reach: SliderControl::new(
                "Edge shadow reach",
                EdgeShadowShape::REACH_RANGE_PX,
                Phosphor::ArrowsOutLineVertical(Weight::Regular),
            )
            .icon_only()
            .readout(|value, _| format!("{} px", value.round())),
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
                .expanding_slider
                .synced_value
                .shown_value()
                / PERCENT_PER_UNIT,
            reach_px: self
                .edge_shadow_reach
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
        self.edge_shadow_opacity.update(ControlMessage::Sample(
            stored.shape.opacity * PERCENT_PER_UNIT,
        ));
        self.edge_shadow_reach
            .update(ControlMessage::Sample(stored.shape.reach_px));
    }

    fn close_sliders(&mut self) {
        self.edge_shadow_opacity.close();
        self.edge_shadow_reach.close();
    }

    pub fn group_collapsed(&mut self) {
        self.close_sliders();
    }

    fn persisted_stored(&self) -> Task<ScreenEdgeMessage> {
        logged_failure_task(
            "screen edge shadow: save".to_owned(),
            sqlite_screen_edge_shadow::save(self.stored_shadow()),
        )
    }

    fn persist_committed_opacity(&self, opacity_percent: f32) -> Task<ScreenEdgeMessage> {
        Task::future(sqlite_screen_edge_shadow::save(self.stored_shadow())).map(
            move |store_outcome| {
                ScreenEdgeMessage::EdgeShadowOpacity(ControlMessage::persisted(
                    opacity_percent,
                    store_outcome,
                ))
            },
        )
    }

    fn persist_committed_reach(&self, reach_px: f32) -> Task<ScreenEdgeMessage> {
        Task::future(sqlite_screen_edge_shadow::save(self.stored_shadow())).map(
            move |store_outcome| {
                ScreenEdgeMessage::EdgeShadowReach(ControlMessage::persisted(
                    reach_px,
                    store_outcome,
                ))
            },
        )
    }

    pub fn update(&mut self, msg: ScreenEdgeMessage) -> Task<ScreenEdgeMessage> {
        match msg {
            ScreenEdgeMessage::ToggleEdgeShadow => {
                self.visibility = self.visibility.toggled();
                self.persisted_stored()
            }
            ScreenEdgeMessage::EdgeShadowOpacity(control) => {
                match self.edge_shadow_opacity.update(control) {
                    SliderAction::Commit(opacity_percent) => {
                        self.persist_committed_opacity(opacity_percent)
                    }
                    SliderAction::None
                    | SliderAction::Opened
                    | SliderAction::Adjust(_)
                    | SliderAction::Right => Task::none(),
                }
            }
            ScreenEdgeMessage::EdgeShadowReach(control) => {
                match self.edge_shadow_reach.update(control) {
                    SliderAction::Commit(reach_px) => self.persist_committed_reach(reach_px),
                    SliderAction::None
                    | SliderAction::Opened
                    | SliderAction::Adjust(_)
                    | SliderAction::Right => Task::none(),
                }
            }
            ScreenEdgeMessage::Adopted(stored) => {
                self.adopt_stored(stored);
                self.persisted_stored()
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct ScreenEdgePanel<'model> {
    pub screen_edge: &'model ScreenEdgeGroup,
}

impl<'model> PanelNode<'model> for ScreenEdgePanel<'model> {
    type Message = ScreenEdgeMessage;
    type Interaction = ScreenEdgeMessage;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::ScreenEdge.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::SquareHalfBottom(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        vec![
            ErasedIndicator(ToggleIndicator {
                toggle: edge_shadow_toggle(self.screen_edge.visibility),
                interaction: ScreenEdgeMessage::ToggleEdgeShadow,
                card: Vec::new(),
            })
            .into(),
            ErasedIndicator(SliderIndicator {
                slider: &self.screen_edge.edge_shadow_opacity,
                on_control: ScreenEdgeMessage::EdgeShadowOpacity,
                describe: SliderControl::readout_hover_card,
            })
            .into(),
            ErasedIndicator(SliderIndicator {
                slider: &self.screen_edge.edge_shadow_reach,
                on_control: ScreenEdgeMessage::EdgeShadowReach,
                describe: SliderControl::readout_hover_card,
            })
            .into(),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for ScreenEdgePanel<'model> {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::ScreenEdge)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::ScreenEdge.title()),
            status: StatusLook::default(),
        })
    }
}
