use sottomano_panel_nodes::group_indicators::node_tree::NodeGestures;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table, shown_hover_card::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use super::{HomeAssistantGroup, HomeAssistantMessage};

const SETUP_SECTION_TITLE: &str = "Setup";
const SERVER_SECTION_TITLE: &str = "Home Assistant";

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

fn setup_gaps_body(access_token: &StoredSecret, config: &Config, _clock: Clock) -> SectionBody {
    let server_gap = config
        .panel_menus
        .home
        .home_assistant
        .configured_server_url()
        .is_none()
        .then_some(SetupGap::ServerUrlUnset);
    let token_gap = (*access_token == StoredSecret::Absent).then_some(SetupGap::AccessTokenMissing);
    SectionBody::from(dictionary_table(
        server_gap.into_iter().chain(token_gap).map(SetupGap::entry),
    ))
}

fn server_body(config: &Config, _config_again: &Config, _clock: Clock) -> SectionBody {
    let server_config = &config.panel_menus.home.home_assistant;
    let server_url = server_config.server_url.trim().to_owned();
    SectionBody::from(dictionary_table([
        LabeledValue::new(
            "Server",
            ValueCell::Link {
                label: server_url.clone(),
                url: server_url,
            },
        ),
        LabeledValue::new("Label", server_config.label.clone()),
    ]))
}

impl HomeAssistantGroup {
    #[must_use]
    pub fn server_card(&self, config: &Config, clock: Clock) -> HoverCard {
        if self.login(config).is_err() {
            let setup_section = Section::shell(
                SETUP_SECTION_TITLE,
                &self.access_token,
                config,
                clock,
                setup_gaps_body,
            );
            return NodeGestures::<HomeAssistantMessage>::default().hover_card([setup_section]);
        }
        let connection_section = self.home.section(|home| {
            SectionBody::from(dictionary_table([LabeledValue::new(
                "Areas",
                home.areas.len().to_string(),
            )]))
        });
        let server_section =
            Section::shell(SERVER_SECTION_TITLE, config, config, clock, server_body);
        NodeGestures::<HomeAssistantMessage>::default()
            .hover_card([server_section, connection_section])
    }
}
