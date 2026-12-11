pub mod home_assistant_group;
pub mod menu_routing;

use sottomano_toml_config::secrets::StoredSecret;

use self::home_assistant_group::HomeAssistantGroup;

pub struct HomeMenu {
    pub home_assistant_group: HomeAssistantGroup,
}

impl HomeMenu {
    #[must_use]
    pub fn new(access_token: StoredSecret) -> Self {
        Self {
            home_assistant_group: HomeAssistantGroup::new(access_token),
        }
    }
}
