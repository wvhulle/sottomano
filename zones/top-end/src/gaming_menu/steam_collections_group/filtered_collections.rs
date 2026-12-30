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
    NodeStateMessage, Presence, group_state_changed, indicator_state_changed,
    panel_node::PanelNode, replace_indicators,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, glyph_icons::icon_glyph::IconGlyph,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::steam_library_indicators::SteamCollectionKey,
    localized_text::localized_quantities::Quantity, menu_handles::menu_group_keys::GamingGroupKey,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_commands::steam_client_pages::SteamCollectionPage;
use sottomano_system_readings::steam_client_files::steam_collections::CollectionMembership;
use sottomano_toml_config::Config;

use super::filtered_collection::{FilteredCollection, OpenCollection};
use crate::gaming_menu::{GamingInput, GamingMenu, menu_routing::GamingMenuMessage};

#[derive(Default)]
pub struct FilteredCollections {
    pub indicators: BTreeMap<SteamCollectionKey, Box<dyn IndicatorNode<FilteredCollections>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum FilteredCollectionsMessage {
    Indicator(KeyedChildEvent<SteamCollectionKey, OpenCollection>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<SteamCollectionKey, OpenCollection>> for FilteredCollectionsMessage {
    fn from(event: KeyedChildEvent<SteamCollectionKey, OpenCollection>) -> Self {
        FilteredCollectionsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for FilteredCollectionsMessage {
    fn from(message: NodeStateMessage) -> Self {
        FilteredCollectionsMessage::State(message)
    }
}

impl Index<SteamCollectionKey> for FilteredCollections {
    type Output = dyn IndicatorNode<FilteredCollections>;

    fn index(&self, key: SteamCollectionKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for FilteredCollections {
    type ChildKey = SteamCollectionKey;
    type Child = dyn IndicatorNode<FilteredCollections>;
    type ChildMessage = OpenCollection;
    type ChildInput<'parent> = ();
    type Message = FilteredCollectionsMessage;

    fn child_keys(&self) -> impl Iterator<Item = SteamCollectionKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for FilteredCollections {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::SteamFilteredCollections.title())
    }
}

impl GroupNode for FilteredCollections {
    type Parent = GamingMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                FilteredCollection::discovered_glyph(),
                "Each filtered collection",
                FilteredCollection::listed_sections(),
            )
            .pressed(&FilteredCollection::listed_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn presence(&self, _input: GamingInput<'_>) -> Presence {
        if self.indicators.is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    fn child_input<'node>(&'node self, _input: GamingInput<'node>) {}

    fn node_glyph(&self) -> IconGlyph {
        FilteredCollection::discovered_glyph()
    }

    fn headline<'node>(
        &'node self,
        _input: GamingInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let summary = format!(
            "{} collections",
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
        message: FilteredCollectionsMessage,
        _input: GamingInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<FilteredCollectionsMessage> {
        match message {
            FilteredCollectionsMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(OpenCollection { collection_id }),
                ..
            }) => ProgramLaunch::from(SteamCollectionPage { collection_id }).into(),
            FilteredCollectionsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            FilteredCollectionsMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: GamingInput<'_>,
        _config: &Config,
    ) -> Subscription<FilteredCollectionsMessage> {
        Subscription::none()
    }

    fn parent_reading_changed(
        &mut self,
        group_key: &GamingGroupKey,
        input: GamingInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<FilteredCollectionsMessage> {
        let filtered = input
            .readings
            .collections
            .get()
            .into_iter()
            .flat_map(|collections| &collections.collections)
            .filter(|collection| collection.membership == CollectionMembership::Filtered)
            .map(SteamCollectionKey::from)
            .map(|collection| (collection.clone(), FilteredCollection::from(collection)))
            .collect();
        replace_indicators(&mut self.indicators, filtered, group_key, &self.state);
        NodeAction::None
    }
}

impl From<KeyedGroupMessage<GamingGroupKey, FilteredCollectionsMessage>> for GamingMenuMessage {
    fn from(keyed: KeyedGroupMessage<GamingGroupKey, FilteredCollectionsMessage>) -> Self {
        GamingMenuMessage::FilteredCollections(keyed.message)
    }
}

impl TryFrom<GamingMenuMessage> for FilteredCollectionsMessage {
    type Error = GamingMenuMessage;

    fn try_from(message: GamingMenuMessage) -> Result<Self, GamingMenuMessage> {
        match message {
            GamingMenuMessage::FilteredCollections(message) => Ok(message),
            other => Err(other),
        }
    }
}
