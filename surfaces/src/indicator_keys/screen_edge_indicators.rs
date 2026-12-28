use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_toml_config::screen_edges::Position;

use crate::edge_resting_form::EdgeRestingForm;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EdgeLayerSetting {
    RestingForm(EdgeRestingForm),
    WindowOverlap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ScreenEdgeIndicatorKey {
    EdgeShadow,
    EdgeShadowOpacity,
    EdgeShadowReach,
    EdgeLayer {
        edge: Position,
        setting: EdgeLayerSetting,
    },
}

impl ScreenEdgeIndicatorKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            ScreenEdgeIndicatorKey::EdgeShadow => "Screen edge shadow",
            ScreenEdgeIndicatorKey::EdgeShadowOpacity => "Edge shadow opacity",
            ScreenEdgeIndicatorKey::EdgeShadowReach => "Edge shadow reach",
            ScreenEdgeIndicatorKey::EdgeLayer { edge, setting } => match setting {
                EdgeLayerSetting::RestingForm(resting_form) => {
                    resting_form_title(edge, resting_form)
                }
                EdgeLayerSetting::WindowOverlap => window_overlap_title(edge),
            },
        }
    }
}

const fn resting_form_title(edge: Position, resting_form: EdgeRestingForm) -> &'static str {
    match (edge, resting_form) {
        (Position::Top, EdgeRestingForm::Shown) => "Top bar shown",
        (Position::Top, EdgeRestingForm::Compact) => "Top bar compact",
        (Position::Top, EdgeRestingForm::Hidden) => "Top bar hidden",
        (Position::Bottom, EdgeRestingForm::Shown) => "Bottom bar shown",
        (Position::Bottom, EdgeRestingForm::Compact) => "Bottom bar compact",
        (Position::Bottom, EdgeRestingForm::Hidden) => "Bottom bar hidden",
        (Position::Left, EdgeRestingForm::Shown) => "Sidebar shown",
        (Position::Left, EdgeRestingForm::Compact) => "Sidebar compact",
        (Position::Left, EdgeRestingForm::Hidden) => "Sidebar hidden",
    }
}

const fn window_overlap_title(edge: Position) -> &'static str {
    match edge {
        Position::Top => "Top bar reserves space",
        Position::Bottom => "Bottom bar reserves space",
        Position::Left => "Sidebar reserves space",
    }
}

impl Display for ScreenEdgeIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
