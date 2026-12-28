use serde::{Deserialize, Serialize};
use sottomano_system_readings::sqlite_state_store::UnknownStoredName;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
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
