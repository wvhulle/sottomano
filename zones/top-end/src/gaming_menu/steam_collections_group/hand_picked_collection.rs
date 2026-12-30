use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, ListedIndicator, NodeAction, NodeGestures,
    NodeStateMessage, group_state_changed, indicator_state_changed, panel_node::PanelNode,
    replace_indicators,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_key::NodeName,
    indicator_keys::steam_library_indicators::SteamAppKey,
    localized_text::localized_quantities::Quantity,
    menu_handles::menu_group_keys::GamingGroupKey,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_commands::steam_client_pages::SteamClientPage;
use sottomano_system_readings::steam_client_files::{
    steam_collections::SteamCollectionId, steam_log_lines::SteamAppId,
};
use sottomano_toml_config::Config;

use super::{
    super::steam_library_entries::SteamLibraryReading, collection_game::CollectionGame,
    installed_collections,
};
use crate::gaming_menu::{GamingInput, GamingMenu, menu_routing::GamingMenuMessage};

pub struct HandPickedCollection {
    pub collection_id: SteamCollectionId,
    pub name: NodeName,
    pub indicators: BTreeMap<SteamAppKey, Box<dyn IndicatorNode<HandPickedCollection>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone, Copy)]
pub struct OpenGamePage {
    pub app_id: SteamAppId,
}

#[derive(Debug, Clone)]
pub enum HandPickedCollectionMessage {
    Indicator(KeyedChildEvent<SteamAppKey, OpenGamePage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct CollectionInput<'parent> {
    pub library: &'parent SteamLibraryReading,
    pub icon_catalog: &'parent IconCatalog,
}

impl From<KeyedChildEvent<SteamAppKey, OpenGamePage>> for HandPickedCollectionMessage {
    fn from(event: KeyedChildEvent<SteamAppKey, OpenGamePage>) -> Self {
        HandPickedCollectionMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for HandPickedCollectionMessage {
    fn from(message: NodeStateMessage) -> Self {
        HandPickedCollectionMessage::State(message)
    }
}

impl Index<SteamAppKey> for HandPickedCollection {
    type Output = dyn IndicatorNode<HandPickedCollection>;

    fn index(&self, key: SteamAppKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for HandPickedCollection {
    type ChildKey = SteamAppKey;
    type Child = dyn IndicatorNode<HandPickedCollection>;
    type ChildMessage = OpenGamePage;
    type ChildInput<'parent> = CollectionInput<'parent>;
    type Message = HandPickedCollectionMessage;

    fn child_keys(&self) -> impl Iterator<Item = SteamAppKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for HandPickedCollection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.name.fmt(formatter)
    }
}

impl HandPickedCollection {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Folders(Weight::Regular).into()
    }

    #[must_use]
    pub fn new(collection_id: SteamCollectionId, name: NodeName) -> Self {
        let state = GroupState::default();
        Self {
            collection_id,
            name,
            indicators: BTreeMap::new(),
            state,
        }
    }
}

impl GroupNode for HandPickedCollection {
    type Parent = GamingMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                CollectionGame::discovered_glyph(),
                "Each game",
                CollectionGame::listed_sections(),
            )
            .pressed(&CollectionGame::listed_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: GamingInput<'node>) -> CollectionInput<'node> {
        CollectionInput {
            library: &input.readings.library_usage,
            icon_catalog: input.icon_catalog,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn headline<'node>(
        &'node self,
        _input: GamingInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let summary = format!(
            "{} games",
            Quantity::count(self.indicators.len()).localized_text(config.calendar.locale)
        );
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Shown(panel_text(&config.theme.font, summary).into()),
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &GamingGroupKey,
        message: HandPickedCollectionMessage,
        _input: GamingInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<HandPickedCollectionMessage> {
        match message {
            HandPickedCollectionMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(OpenGamePage { app_id }),
                ..
            }) => ProgramLaunch::from(SteamClientPage::GameDetails(app_id)).into(),
            HandPickedCollectionMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            HandPickedCollectionMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: GamingInput<'_>,
        _config: &Config,
    ) -> Subscription<HandPickedCollectionMessage> {
        Subscription::none()
    }

    fn parent_reading_changed(
        &mut self,
        group_key: &GamingGroupKey,
        input: GamingInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<HandPickedCollectionMessage> {
        installed_collections(input.readings)
            .into_iter()
            .filter(|installed| installed.collection.collection_id == self.collection_id)
            .for_each(|installed| {
                self.name = NodeName::Named(installed.collection.name.clone().into());
                let games = installed
                    .members
                    .into_iter()
                    .map(|member| SteamAppKey::from(member.installed_app))
                    .map(|app| (app.clone(), CollectionGame::from(app)))
                    .collect();
                replace_indicators(&mut self.indicators, games, group_key, &self.state);
            });
        NodeAction::None
    }
}

impl From<KeyedGroupMessage<GamingGroupKey, HandPickedCollectionMessage>> for GamingMenuMessage {
    fn from(keyed: KeyedGroupMessage<GamingGroupKey, HandPickedCollectionMessage>) -> Self {
        let GamingGroupKey::SteamCollection(collection_id) = keyed.key else {
            unreachable!("only a collection sends collection messages")
        };
        GamingMenuMessage::SteamCollection(collection_id, keyed.message)
    }
}

impl TryFrom<GamingMenuMessage> for HandPickedCollectionMessage {
    type Error = GamingMenuMessage;

    fn try_from(message: GamingMenuMessage) -> Result<Self, GamingMenuMessage> {
        match message {
            GamingMenuMessage::SteamCollection(_collection_id, message) => Ok(message),
            other => Err(other),
        }
    }
}
