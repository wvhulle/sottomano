use std::fmt::{Display, Formatter, Result as FmtResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProtectionIndicatorKey {
    UnresolvedDetections,
    ProtectionState,
    SignatureFreshness,
    ScanProgress,
}

impl Display for ProtectionIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            ProtectionIndicatorKey::UnresolvedDetections => "Unresolved detections",
            ProtectionIndicatorKey::ProtectionState => "Protection",
            ProtectionIndicatorKey::SignatureFreshness => "Signature freshness",
            ProtectionIndicatorKey::ScanProgress => "Scan",
        })
    }
}
