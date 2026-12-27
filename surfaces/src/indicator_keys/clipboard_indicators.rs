use std::fmt::{Display, Formatter, Result as FmtResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipboardIndicatorKey {
    CurrentClipboard,
}

impl Display for ClipboardIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            ClipboardIndicatorKey::CurrentClipboard => "Current",
        })
    }
}
