use sottomano_system_readings::sqlite_state_store::UnknownStoredName;
use sottomano_toml_config::screen_edges::{PerEdge, Position};

use crate::group_indicators::toggle_control::SwitchPosition;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EdgeRestingForm {
    #[default]
    Shown,
    Compact,
    Hidden,
}

impl EdgeRestingForm {
    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            EdgeRestingForm::Shown => "shown",
            EdgeRestingForm::Compact => "compact",
            EdgeRestingForm::Hidden => "hidden",
        }
    }
}

impl TryFrom<String> for EdgeRestingForm {
    type Error = UnknownStoredName;

    fn try_from(stored: String) -> Result<Self, Self::Error> {
        match stored.as_str() {
            "shown" => Ok(EdgeRestingForm::Shown),
            "compact" => Ok(EdgeRestingForm::Compact),
            "hidden" => Ok(EdgeRestingForm::Hidden),
            _ => Err(UnknownStoredName {
                column: "edge resting form",
                stored,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowOverlap {
    #[default]
    Reserved,
    Overlapped,
}

impl WindowOverlap {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            WindowOverlap::Reserved => WindowOverlap::Overlapped,
            WindowOverlap::Overlapped => WindowOverlap::Reserved,
        }
    }

    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            WindowOverlap::Reserved => "reserved",
            WindowOverlap::Overlapped => "overlapped",
        }
    }
}

impl TryFrom<String> for WindowOverlap {
    type Error = UnknownStoredName;

    fn try_from(stored: String) -> Result<Self, Self::Error> {
        match stored.as_str() {
            "reserved" => Ok(WindowOverlap::Reserved),
            "overlapped" => Ok(WindowOverlap::Overlapped),
            _ => Err(UnknownStoredName {
                column: "edge window overlap",
                stored,
            }),
        }
    }
}

impl From<WindowOverlap> for SwitchPosition {
    fn from(window_overlap: WindowOverlap) -> Self {
        match window_overlap {
            WindowOverlap::Reserved => SwitchPosition::On,
            WindowOverlap::Overlapped => SwitchPosition::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EdgeLayerBehaviour {
    pub resting_form: EdgeRestingForm,
    pub window_overlap: WindowOverlap,
}

pub type EdgeLayerBehaviours = PerEdge<EdgeLayerBehaviour>;

#[must_use]
pub const fn stored_edge_name(position: Position) -> &'static str {
    match position {
        Position::Top => "top",
        Position::Bottom => "bottom",
        Position::Left => "left",
    }
}

pub fn stored_edge(stored: String) -> Result<Position, UnknownStoredName> {
    match stored.as_str() {
        "top" => Ok(Position::Top),
        "bottom" => Ok(Position::Bottom),
        "left" => Ok(Position::Left),
        _ => Err(UnknownStoredName {
            column: "screen edge",
            stored,
        }),
    }
}
