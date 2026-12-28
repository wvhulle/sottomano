use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

use super::layer_appearance_indicators::LayerIndicatorKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SidebarIndicatorKey {
    WorkspacesSidebar,
    Layer(LayerIndicatorKey),
    AutoCollapse,
}

impl SidebarIndicatorKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            SidebarIndicatorKey::WorkspacesSidebar => "Workspaces sidebar",
            SidebarIndicatorKey::Layer(layer_key) => layer_key.title(),
            SidebarIndicatorKey::AutoCollapse => "Auto-collapse unused workspaces",
        }
    }
}

impl Display for SidebarIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}

impl From<LayerIndicatorKey> for SidebarIndicatorKey {
    fn from(layer_key: LayerIndicatorKey) -> Self {
        SidebarIndicatorKey::Layer(layer_key)
    }
}
