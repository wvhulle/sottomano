use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::steam_library_indicators::SteamAppKey,
    localized_text::localized_quantities::Quantity,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_commands::steam_client_pages::SteamClientPage;
use sottomano_system_readings::steam_client_files::{
    steam_collections::SteamCollectionId, steam_log_lines::SteamAppId,
};
use sottomano_toml_config::Config;

use super::{
    super::steam_library_entries::{LibraryEntry, SteamLibraryReading},
    collection_game::CollectionGame,
};

pub struct HandPickedCollection {
    pub collection_id: SteamCollectionId,
    pub name: NodeName,
    pub indicators: ChildNodes<HandPickedCollection>,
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
        &self.indicators[key]
    }
}

impl PanelNode for HandPickedCollection {
    type ChildKey = SteamAppKey;
    type Child = dyn IndicatorNode<HandPickedCollection>;
    type ChildMessage = OpenGamePage;
    type ChildInput<'parent> = CollectionInput<'parent>;
    type Message = HandPickedCollectionMessage;

    fn child_keys(&self) -> impl Iterator<Item = SteamAppKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for HandPickedCollection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.name.fmt(formatter)
    }
}

impl HandPickedCollection {
    #[must_use]
    pub fn new(collection_id: SteamCollectionId, name: NodeName) -> Self {
        let state = GroupState::from(IndicatorGroupKey::durable(
            IndicatorGroupFamily::SteamCollection,
            collection_id.to_string(),
        ));
        Self {
            collection_id,
            name,
            indicators: ChildNodes::default(),
            state,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        input: CollectionInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, HandPickedCollectionMessage>> {
        self.indicators
            .menu_rows(input, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        input: CollectionInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, HandPickedCollectionMessage> {
        let summary = format!(
            "{} games",
            Quantity::count(self.indicators.entries.len()).localized_text(config.calendar.locale)
        );
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Folders(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Shown(panel_text(&config.theme.font, summary).into()),
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        input: CollectionInput<'_>,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        self.indicators.named_card(row, input, config, clock)
    }

    pub fn reconcile_games<'library>(
        &mut self,
        members: impl IntoIterator<Item = LibraryEntry<'library>>,
    ) {
        let apps: Vec<SteamAppKey> = members
            .into_iter()
            .map(|member| SteamAppKey::from(member.installed_app))
            .collect();
        self.indicators
            .entries
            .retain(|app, _entry| apps.contains(app));
        apps.into_iter().for_each(|app| {
            self.indicators
                .renew_quiet(&self.state, app.clone(), CollectionGame::from(app));
        });
    }

    pub fn update(
        &mut self,
        message: HandPickedCollectionMessage,
    ) -> NodeAction<HandPickedCollectionMessage> {
        match message {
            HandPickedCollectionMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(OpenGamePage { app_id }),
                ..
            }) => ProgramLaunch::from(SteamClientPage::GameDetails(app_id)).into(),
            HandPickedCollectionMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => self
                .indicators
                .child_state_changed(key, message, &self.state),
            HandPickedCollectionMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
