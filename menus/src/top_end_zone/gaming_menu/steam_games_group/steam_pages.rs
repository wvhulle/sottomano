use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_commands::steam_client_pages::SteamClientPage;
use sottomano_system_readings::steam_client_files::steam_log_lines::SteamAppId;
use sottomano_toml_config::Config;

use crate::group_indicators::node_tree::{
    GestureResponse, HoverCarded, IndicatorState, NodeAction, NodeCard, NodeGesture, NodeGestures,
    NodePlace, NodeStateMessage, PanelItem, PanelNode,
};

const PCGAMINGWIKI_APPID_REDIRECT: &str = "https://www.pcgamingwiki.com/api/appid.php";
pub struct SteamPageLink {
    pub name: &'static str,
    pub glyph: Phosphor,
    pub page: SteamClientPage,
    pub does: &'static str,
}

impl SteamPageLink {
    pub(super) fn launch(app_id: SteamAppId) -> Self {
        Self {
            name: "Launch",
            glyph: Phosphor::Play(Weight::Regular),
            page: SteamClientPage::GameLaunch(app_id),
            does: "launch this game through Steam",
        }
    }

    pub(super) fn controller_config(app_id: SteamAppId) -> Self {
        Self {
            name: "Controller config",
            glyph: Phosphor::GameController(Weight::Regular),
            page: SteamClientPage::ControllerConfiguration(app_id),
            does: "open Steam's controller configuration for this game",
        }
    }

    pub(super) fn store_page(app_id: SteamAppId) -> Self {
        Self {
            name: "Steam page",
            glyph: Phosphor::ArrowSquareOut(Weight::Regular),
            page: SteamClientPage::GameDetails(app_id),
            does: "open this game's page in Steam",
        }
    }
}

pub struct SteamPageLinkRow {
    pub link: SteamPageLink,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum PageLinkMessage {
    Open,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for PageLinkMessage {
    fn from(message: NodeStateMessage) -> Self {
        PageLinkMessage::State(message)
    }
}

impl SteamPageLinkRow {
    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, PageLinkMessage> {
        IconGlyph::from(self.link.glyph).view(config.theme.font.icon_size_px, text_color)
    }
}

impl PanelNode for SteamPageLinkRow {
    type Message = PageLinkMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        place: NodePlace,
    ) -> Element<'node, PageLinkMessage> {
        match place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, place)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .pressed_by(self.gestures(config, place))
                .view(&self.state, config),
            NodePlace::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _input: NodePlace,
    ) -> NodeGestures<'node, PageLinkMessage> {
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: self.link.does.into(),
                response: GestureResponse::Sends(PageLinkMessage::Open),
            }],
        }
    }

    fn update(
        &mut self,
        message: PageLinkMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<PageLinkMessage> {
        match message {
            PageLinkMessage::State(message) => self.state.update(message),
            PageLinkMessage::Open => NodeAction::None,
        }
    }
}

impl HoverCarded for SteamPageLinkRow {
    type CardInput<'input> = NodePlace;

    fn name(&self) -> NodeName {
        NodeName::fixed(self.link.name)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let sections = {
            match self.link.page {
                SteamClientPage::GameDetails(app_id) => vec![Section::new(
                    "Guides",
                    dictionary_table([LabeledValue::new(
                        "Fixes and settings",
                        ValueCell::Link {
                            label: "PCGamingWiki".to_owned(),
                            url: format!("{PCGAMINGWIKI_APPID_REDIRECT}?appid={}", app_id.number),
                        },
                    )]),
                )],
                _ => Vec::new(),
            }
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
