use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
    NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table, shown_hover_card::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_commands::steam_client_pages::SteamClientPage;
use sottomano_system_readings::steam_client_files::steam_log_lines::SteamAppId;
use sottomano_toml_config::Config;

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
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, PageLinkMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, ())
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .pressed_by(self.gestures(config, ()))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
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
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<PageLinkMessage> {
        match message {
            PageLinkMessage::State(message) => self.state.update(message, parent_state),
            PageLinkMessage::Open => NodeAction::None,
        }
    }
}

impl CardedNode for SteamPageLinkRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(self.link.name)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            match self.link.page {
                SteamClientPage::GameDetails(app_id) => vec![Section::shell(
                    "Guides",
                    &app_id,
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
                )],
                _ => Vec::new(),
            }
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
