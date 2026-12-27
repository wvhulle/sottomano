use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode, PinState, RestoredStates,
    },
    row_selection::RowSelection,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::steam_client_files::{
    steam_collections::SteamCollectionId, steam_library_usage::SteamLibraryUsageSource,
    steam_log_lines::SteamAppId,
};
use sottomano_toml_config::Config;

use super::{
    super::steam_library_entries::{LibraryEntry, library_entries, library_share},
    collection_game::{CollectionGame, CollectionGameFromParent, CollectionGameMessage},
};

fn folders_view<'node, Message: 'node>(config: &Config) -> Element<'node, Message> {
    IconGlyph::from(Phosphor::Folders(Weight::Regular))
        .view(config.theme.font.icon_size_px, text_color)
}

pub struct HandPickedCollection {
    pub collection_id: SteamCollectionId,
    pub name: NodeName,
    pub games: Vec<CollectionGame>,
    pub stored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum HandPickedCollectionMessage {
    Game(SteamAppId, CollectionGameMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for HandPickedCollectionMessage {
    fn from(message: NodeStateMessage) -> Self {
        HandPickedCollectionMessage::State(message)
    }
}

#[derive(Clone, Copy)]
pub struct CollectionFromParent<'parent> {
    pub library: &'parent LatestSourceValue<SteamLibraryUsageSource>,
    pub icon_catalog: &'parent IconCatalog,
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
            games: Vec::new(),
            stored: RestoredStates::Unrestored,
            state,
        }
    }

    fn game_input<'node>(
        game: &CollectionGame,
        from_parent: CollectionFromParent<'node>,
    ) -> Option<CollectionGameFromParent<'node>> {
        let library_usage = from_parent.library.get()?;
        let library_entry = library_entries(library_usage)
            .find(|entry| entry.installed_app.app_id == game.app_id)?;
        Some(CollectionGameFromParent {
            library_entry,
            library_share: library_share(library_entry.installed_app, library_usage),
            library: from_parent.library,
            icon_catalog: from_parent.icon_catalog,
        })
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: CollectionFromParent<'node>,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, HandPickedCollectionMessage>> {
        self.placed_rows(
            config,
            clock,
            from_parent,
            DrawPlacement::IndicatorRow(layout),
            RowSelection::Listed,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: CollectionFromParent<'node>,
        place: DrawPlacement,
        selection: RowSelection,
        placed: impl Fn(&IndicatorState, Element<'node, HandPickedCollectionMessage>) -> Placed,
    ) -> Vec<Placed> {
        self.games
            .iter()
            .filter(|game| selection.admits(game.state.effective_pin(&self.state)))
            .filter_map(|game| {
                let app_id = game.app_id;
                let game_input = Self::game_input(game, from_parent)?;
                Some(placed(
                    &game.state,
                    game.view(config, clock, place, game_input, &self.state)
                        .map(move |message| HandPickedCollectionMessage::Game(app_id, message)),
                ))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        clock: Clock,
        from_parent: CollectionFromParent<'_>,
        row: &NodeName,
    ) -> Option<HoverCard> {
        let game = self.games.iter().find(|game| game.name() == *row)?;
        let game_input = Self::game_input(game, from_parent)?;
        Some(game.hover_card(config, clock, game_input, &self.state))
    }

    pub fn reconcile_games<'library>(
        &mut self,
        members: impl IntoIterator<Item = LibraryEntry<'library>>,
    ) {
        let members: Vec<LibraryEntry<'library>> = members.into_iter().collect();
        self.games.retain(|game| {
            members
                .iter()
                .any(|member| member.installed_app.app_id == game.app_id)
        });
        members.into_iter().for_each(|member| {
            let app_id = member.installed_app.app_id;
            if self.games.iter().any(|game| game.app_id == app_id) {
                return;
            }
            let app_name = member.installed_app.name.clone();
            let mut state = IndicatorState::from(
                self.state
                    .row_key(&NodeName::Named(app_name.clone().into())),
            );
            self.stored.prepare(&mut state);
            self.games.push(CollectionGame {
                app_id,
                app_name,
                state,
            });
        });
    }

    fn forward_to_games(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<HandPickedCollectionMessage> {
        NodeAction::Batch(
            self.games
                .iter_mut()
                .map(|game| {
                    let app_id = game.app_id;
                    game.update(
                        CollectionGameMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(move |message| HandPickedCollectionMessage::Game(app_id, message))
                })
                .collect(),
        )
    }
}

impl PanelNode for HandPickedCollection {
    type Message = HandPickedCollectionMessage;
    type FromParent<'parent> = CollectionFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, HandPickedCollectionMessage> {
        let summary = panel_text(
            &config.theme.font,
            format!(
                "{} games",
                Quantity::count(self.games.len()).localized_text(config.calendar.locale)
            ),
        );
        match placement {
            DrawPlacement::GroupRow(layout) | DrawPlacement::IndicatorRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name.to_string())
                    .icon(move |_engagement| folders_view(config))
                    .value(summary)
                    .toggles(self.state.toggles(config, [])),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(folders_view(config))
                        .value(summary.into())
                        .group_view(&self.state, config)
                });
                Row::with_children(headline.into_iter().chain(self.placed_rows(
                    config,
                    clock,
                    from_parent,
                    placement,
                    RowSelection::Pinned,
                    |_row_state, element| element,
                )))
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => row![folders_view(config), summary]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: HandPickedCollectionMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<HandPickedCollectionMessage> {
        match message {
            HandPickedCollectionMessage::Game(app_id, message) => {
                let Some(game) = self.games.iter_mut().find(|game| game.app_id == app_id) else {
                    return NodeAction::None;
                };
                game.update(message, config, clock, &self.state)
                    .map(move |message| HandPickedCollectionMessage::Game(app_id, message))
            }
            HandPickedCollectionMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.stored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_games(&message, config, clock),
                ])
            }
            HandPickedCollectionMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_games(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
