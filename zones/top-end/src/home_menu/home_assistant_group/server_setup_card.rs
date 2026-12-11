use sottomano_panel_nodes::group_indicators::node_tree::PanelNode;
use sottomano_surfaces::hover_cards::{
    hover_card_body::{
        Section, SectionBadge, SectionBody, dictionary_table, hover_card_source_delivery::HoverCard,
    },
    value_cells::{LabeledValue, ValueCell},
};
use sottomano_toml_config::Config;

use super::HomeAssistantGroup;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupGap {
    ServerUrlUnset,
    AccessTokenMissing,
}

impl SetupGap {
    #[must_use]
    pub fn entry(self) -> LabeledValue {
        match self {
            SetupGap::ServerUrlUnset => {
                LabeledValue::new("panel_menus.home.home_assistant.server_url", "empty")
            }
            SetupGap::AccessTokenMissing => {
                LabeledValue::new("secrets.home_assistant_token", "no readable token file")
            }
        }
    }
}

impl HomeAssistantGroup {
    #[must_use]
    pub fn server_card(&self, config: &Config) -> HoverCard {
        let login = match self.login(config) {
            Ok(login) => login,
            Err(setup_gaps) => {
                let setup_section = Section {
                    title: "Setup",
                    badge: SectionBadge::ShellBuilt,
                    body: SectionBody::from(dictionary_table(
                        setup_gaps.into_iter().map(SetupGap::entry),
                    )),
                };
                return self.gestures(config, ()).hover_card([setup_section]);
            }
        };
        let server_entry = vec![
            LabeledValue::new(
                "Server",
                ValueCell::Link {
                    label: login.server_url.clone(),
                    url: login.server_url,
                },
            ),
            LabeledValue::new("Label", login.label),
        ];
        let connection_section = self.home.section(|home| {
            SectionBody::from(dictionary_table([LabeledValue::new(
                "Areas",
                home.areas.len().to_string(),
            )]))
        });
        let server_section = Section {
            title: "Home Assistant",
            badge: SectionBadge::ShellBuilt,
            body: SectionBody::from(dictionary_table(server_entry)),
        };
        self.gestures(config, ())
            .hover_card([server_section, connection_section])
    }
}
