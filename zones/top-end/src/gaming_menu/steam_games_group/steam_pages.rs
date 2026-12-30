use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    press_actions::{MouseGesture, PressAction},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, GestureResponse, IndicatorNode, NodeGestures, PressStates, SectionNode,
    panel_node::PanelNode,
    press_states::{PressNode, PressOffer},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
};
use sottomano_system_commands::steam_client_pages::SteamClientPage;
use sottomano_system_readings::steam_client_files::steam_log_lines::SteamAppId;
use sottomano_toml_config::Config;

use super::{RunningGameActivity, SteamGame, SteamGameIndicatorMessage};

const PCGAMINGWIKI_APPID_REDIRECT: &str = "https://www.pcgamingwiki.com/api/appid.php";

pub struct SteamPageLink {
    pub state: ChildState,
    pub title: &'static str,
    pub glyph: Phosphor,
    pub page: SteamClientPage,
    pub app_id: SteamAppId,
    pub sections: BTreeMap<SteamPageSection, SectionNode<SteamPageLink>>,
    pub press_states: PressStates<SteamPageLink, ()>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SteamPageSection {
    Guides,
}

fn opens_page(does: &'static str) -> PressStates<SteamPageLink, ()> {
    PressStates {
        current: |_node, _input| PressOffer::Offered(()),
        presses: BTreeMap::from([(
            (),
            vec![PressNode {
                gesture: MouseGesture::LeftClick,
                does,
                respond: |node: &SteamPageLink, (), _input, _config| {
                    GestureResponse::Sends(SteamGameIndicatorMessage::OpenPage(node.page))
                },
            }],
        )]),
    }
}

impl SteamPageLink {
    pub(super) fn controller_config(app_id: SteamAppId) -> Self {
        Self {
            state: ChildState::default(),
            title: "Controller config",
            glyph: Phosphor::GameController(Weight::Regular),
            page: SteamClientPage::ControllerConfiguration(app_id),
            app_id,
            sections: BTreeMap::new(),
            press_states: opens_page("open Steam's controller configuration for this game"),
        }
    }

    pub(super) fn store_page(app_id: SteamAppId) -> Self {
        Self {
            state: ChildState::default(),
            title: "Steam page",
            glyph: Phosphor::ArrowSquareOut(Weight::Regular),
            page: SteamClientPage::GameDetails(app_id),
            app_id,
            sections: BTreeMap::from([(
                SteamPageSection::Guides,
                SectionNode::<SteamPageLink>::listed("Guides", |node, _activity, config, clock| {
                    Section::shell(
                        "Guides",
                        &node.app_id,
                        config,
                        clock,
                        |app_id, _config, _clock| {
                            SectionBody::from(dictionary_table([LabeledValue::new(
                                "Fixes and settings",
                                ValueCell::Link {
                                    label: "PCGamingWiki".to_owned(),
                                    url: format!(
                                        "{PCGAMINGWIKI_APPID_REDIRECT}?appid={}",
                                        app_id.number
                                    ),
                                },
                            )]))
                        },
                    )
                }),
            )]),
            press_states: opens_page("open this game's page in Steam"),
        }
    }
}

impl Display for SteamPageLink {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.title)
    }
}

impl Index<SteamPageSection> for SteamPageLink {
    type Output = SectionNode<SteamPageLink>;

    fn index(&self, section: SteamPageSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SteamPageLink {
    type ChildKey = SteamPageSection;
    type Child = SectionNode<SteamPageLink>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = RunningGameActivity<'parent>;
    type Message = SteamGameIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = SteamPageSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SteamGame> for SteamPageLink {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        self.glyph.into()
    }

    fn icon<'node>(
        &'node self,
        _input: RunningGameActivity<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SteamGameIndicatorMessage> {
        IconGlyph::from(self.glyph).view(config.theme.font.icon_size_px, text_color)
    }

    fn gestures<'node>(
        &'node self,
        input: RunningGameActivity<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, SteamGameIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
