use serde::{Deserialize, Serialize};
use sottomano_bus_contract::browser_page_reports::NewTabPlacement;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct BrowserWindowsConfig {
    pub new_tab_placement: NewTabPlacement,
}
