use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, Presence,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::steam_library_indicators::SteamCollectionKey,
    localized_text::localized_quantities::Quantity,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_commands::steam_client_pages::SteamCollectionPage;
use sottomano_system_readings::steam_client_files::steam_collections::SteamCollection;
use sottomano_toml_config::Config;

use super::filtered_collection::{FilteredCollection, OpenCollection, funnel_view};

pub struct FilteredCollections {
    pub indicators: ChildNodes<FilteredCollections>,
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
        &self.indicators[key]
    }
}

impl PanelNode for FilteredCollections {
    type ChildKey = SteamCollectionKey;
    type Child = dyn IndicatorNode<FilteredCollections>;
    type ChildMessage = OpenCollection;
    type ChildInput<'parent> = ();
    type Message = FilteredCollectionsMessage;

    fn child_keys(&self) -> impl Iterator<Item = SteamCollectionKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for FilteredCollections {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::SteamFilteredCollections.title())
    }
}

impl Default for FilteredCollections {
    fn default() -> Self {
        Self {
            indicators: ChildNodes::default(),
            state: GroupState::from(IndicatorGroupKey::sole(
                IndicatorGroupFamily::SteamFilteredCollections,
            )),
        }
    }
}

impl FilteredCollections {
    #[must_use]
    pub fn presence(&self) -> Presence {
        if self.indicators.entries.is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, FilteredCollectionsMessage>> {
        self.indicators
            .menu_rows((), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, FilteredCollectionsMessage> {
        let summary = format!(
            "{} collections",
            Quantity::count(self.indicators.entries.len()).localized_text(config.calendar.locale)
        );
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: funnel_view(config),
                value: HeadlineValue::Shown(panel_text(&config.theme.font, summary).into()),
                gestures: NodeGestures::default(),
            },
            (),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators.named_card(row, (), config, clock)
    }

    pub fn reconcile_collections<'collections>(
        &mut self,
        filtered: impl IntoIterator<Item = &'collections SteamCollection>,
    ) {
        let collections: Vec<SteamCollectionKey> =
            filtered.into_iter().map(SteamCollectionKey::from).collect();
        self.indicators
            .entries
            .retain(|collection, _entry| collections.contains(collection));
        collections.into_iter().for_each(|collection| {
            self.indicators.renew_quiet(
                &self.state,
                collection.clone(),
                FilteredCollection::from(collection),
            );
        });
    }

    pub fn update(
        &mut self,
        message: FilteredCollectionsMessage,
    ) -> NodeAction<FilteredCollectionsMessage> {
        match message {
            FilteredCollectionsMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(OpenCollection { collection_id }),
                ..
            }) => ProgramLaunch::from(SteamCollectionPage { collection_id }).into(),
            FilteredCollectionsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => self
                .indicators
                .child_state_changed(key, message, &self.state),
            FilteredCollectionsMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
