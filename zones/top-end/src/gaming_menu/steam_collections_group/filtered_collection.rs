use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_compositor_model::program_launches::ProgramLaunch;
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
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_key::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_commands::steam_client_pages::SteamCollectionPage;
use sottomano_system_readings::steam_client_files::steam_collections::SteamCollectionId;
use sottomano_toml_config::Config;

pub(super) fn funnel_view<'node, Message: 'node>(config: &Config) -> Element<'node, Message> {
    IconGlyph::from(Phosphor::Funnel(Weight::Regular))
        .view(config.theme.font.icon_size_px, text_color)
}

pub struct FilteredCollection {
    pub collection_id: SteamCollectionId,
    pub collection_name: String,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum FilteredCollectionMessage {
    OpenInSteam,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for FilteredCollectionMessage {
    fn from(message: NodeStateMessage) -> Self {
        FilteredCollectionMessage::State(message)
    }
}

impl PanelNode for FilteredCollection {
    type Message = FilteredCollectionMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, FilteredCollectionMessage> {
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => self
                .gestures(config, ())
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| funnel_view(config))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(funnel_view(config))
                .pressed_by(self.gestures(config, ()))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, FilteredCollectionMessage> {
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: "open this collection in Steam".into(),
                response: GestureResponse::Sends(FilteredCollectionMessage::OpenInSteam),
            }],
        }
    }

    fn update(
        &mut self,
        message: FilteredCollectionMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<FilteredCollectionMessage> {
        match message {
            FilteredCollectionMessage::OpenInSteam => ProgramLaunch::from(SteamCollectionPage {
                collection_id: self.collection_id.clone(),
            })
            .into(),
            FilteredCollectionMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for FilteredCollection {
    fn name(&self) -> NodeName {
        NodeName::Named(self.collection_name.clone().into())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([])
    }
}
