use std::{
    borrow::Borrow,
    fmt::{Display, Formatter, Result as FmtResult},
};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct GuestName(String);

impl From<String> for GuestName {
    fn from(guest_name: String) -> Self {
        GuestName(guest_name)
    }
}

impl Borrow<str> for GuestName {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl Display for GuestName {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(&self.0)
    }
}
