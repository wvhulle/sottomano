use std::sync::Arc;

use corredo::engagement::Engagement;
use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, CardedNode, NodeValue};
use sottomano_surfaces::{
    background_runtime::background_work::pushed_subscription,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
};
use sottomano_system_readings::{Source, system_protocol_clients::dbus_desktop_buses::SystemBus};

use crate::display_menu::wallpaper_group::{article::WallpaperArticle, place::WallpaperPlace};
mod article;
mod photo_credit;
mod place;
pub mod wallpaper_lookup;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{Alignment, Element, Subscription, widget::row};
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage, PanelItem,
    PanelNode, PinState, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::OnBus;
use sottomano_toml_config::{Config, SecretPaths, secrets::StoredSecret};

use self::{
    article::WallpaperArticleLink,
    photo_credit::WallpaperPhoto,
    place::WallpaperPlaceName,
    wallpaper_lookup::{Lookup, WallpaperLookup},
};

pub struct WallpaperGroup {
    pub lookup: LatestSourceValue<Lookup>,
    pub unsplash_key: StoredSecret,
    pub wallpaper_lookup: WallpaperLookup,
    pub wallpaper_place: WallpaperPlaceName,
    pub wallpaper_article: WallpaperArticleLink,
    pub wallpaper_photo: WallpaperPhoto,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum WallpaperMessage {
    Lookup(Box<Result<Arc<Lookup>, <Lookup as Source>::SourceError>>),
    WallpaperLookup(NodeStateMessage),
    WallpaperPlace(NodeStateMessage),
    WallpaperArticle(NodeStateMessage),
    WallpaperPhoto(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for WallpaperMessage {
    fn from(message: NodeStateMessage) -> Self {
        WallpaperMessage::State(message)
    }
}

impl WallpaperGroup {
    #[must_use]
    pub fn new(secrets: &SecretPaths) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::Wallpaper,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            system_bus: BusLink::Connecting,
            lookup: LatestSourceValue::keyed_by_secret(&secrets.unsplash_access_key),
            unsplash_key: secrets.unsplash_access_key.clone(),
            wallpaper_lookup: WallpaperLookup {
                state: row_state(wallpaper_lookup::WALLPAPER_LOOKUP_NAME),
            },
            wallpaper_place: WallpaperPlaceName {
                state: row_state(place::WALLPAPER_PLACE_NAME),
            },
            wallpaper_article: WallpaperArticleLink {
                state: row_state(article::WALLPAPER_ARTICLE_NAME),
            },
            wallpaper_photo: WallpaperPhoto {
                state: row_state(photo_credit::WALLPAPER_PHOTO_NAME),
            },
            state,
        }
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, WallpaperMessage> {
        self.wallpaper_lookup
            .view(config, clock, place, &self.lookup, &self.state)
            .map(WallpaperMessage::WallpaperLookup)
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, WallpaperMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        [
            (self.presence_of_wallpaper_lookup() == Presence::Listed).then(|| {
                self.wallpaper_lookup.state.menu_item(
                    self.wallpaper_lookup
                        .view(config, clock, place, &self.lookup, &self.state)
                        .map(WallpaperMessage::WallpaperLookup),
                    &self.state,
                )
            }),
            (self.presence_of_wallpaper_place() == Presence::Listed).then(|| {
                self.wallpaper_place.state.menu_item(
                    self.wallpaper_place
                        .view(config, clock, place, &self.lookup, &self.state)
                        .map(WallpaperMessage::WallpaperPlace),
                    &self.state,
                )
            }),
            (self.presence_of_wallpaper_article() == Presence::Listed).then(|| {
                self.wallpaper_article.state.menu_item(
                    self.wallpaper_article
                        .view(config, clock, place, &self.lookup, &self.state)
                        .map(WallpaperMessage::WallpaperArticle),
                    &self.state,
                )
            }),
            (self.presence_of_wallpaper_photo() == Presence::Listed).then(|| {
                self.wallpaper_photo.state.menu_item(
                    self.wallpaper_photo
                        .view(config, clock, place, &self.lookup, &self.state)
                        .map(WallpaperMessage::WallpaperPhoto),
                    &self.state,
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WallpaperMessage> {
        NodeAction::Batch(vec![
            self.wallpaper_lookup
                .update(message.clone(), config, clock, &self.state)
                .map(WallpaperMessage::WallpaperLookup),
            self.wallpaper_place
                .update(message.clone(), config, clock, &self.state)
                .map(WallpaperMessage::WallpaperPlace),
            self.wallpaper_article
                .update(message.clone(), config, clock, &self.state)
                .map(WallpaperMessage::WallpaperArticle),
            self.wallpaper_photo
                .update(message.clone(), config, clock, &self.state)
                .map(WallpaperMessage::WallpaperPhoto),
        ])
    }

    #[must_use]
    pub fn presence_of_wallpaper_photo(&self) -> Presence {
        let lookup = &self.lookup;
        match NodeValue::from(lookup).unlisted_while_missing() {
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Listed,
        }
    }

    #[must_use]
    pub fn presence_of_wallpaper_lookup(&self) -> Presence {
        let lookup = &self.lookup;
        match NodeValue::from(lookup) {
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Listed,
        }
    }

    #[must_use]
    pub fn presence_of_wallpaper_place(&self) -> Presence {
        let lookup = &self.lookup;
        match NodeValue::from(lookup).unlisted_while_missing() {
            NodeValue::Fresh(found) | NodeValue::Stale(found) => match found.place {
                WallpaperPlace::Named(_) => Presence::Listed,
                WallpaperPlace::Unnamed => Presence::Unlisted,
            },
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Valueless => Presence::Listed,
        }
    }

    #[must_use]
    pub fn presence_of_wallpaper_article(&self) -> Presence {
        let lookup = &self.lookup;
        match NodeValue::from(lookup).unlisted_while_missing() {
            NodeValue::Fresh(found) | NodeValue::Stale(found) => match found.article {
                WallpaperArticle::Found(_) => Presence::Listed,
                WallpaperArticle::Unmatched => Presence::Unlisted,
            },
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Valueless => Presence::Listed,
        }
    }
}

impl PanelNode for WallpaperGroup {
    type Message = WallpaperMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, WallpaperMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, WallpaperMessage> {
            IconGlyph::from(Phosphor::Mountains(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(
                        config,
                        clock,
                        DrawPlacement::Handle(Engagement::default()),
                    ))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::Handle(_) => row![
                icon_view(config),
                self.headline_view(config, clock, placement)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| {
                    PanelItem::new(icon_view(config))
                        .value(self.headline_view(config, clock, placement))
                        .group_view(&self.state, config)
                })
                .into_iter()
                .chain(
                    [
                        (self.wallpaper_lookup.state.effective_pin(&self.state)
                            == PinState::Pinned
                            && self.presence_of_wallpaper_lookup() == Presence::Listed)
                            .then(|| {
                                self.wallpaper_lookup
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        &self.lookup,
                                        &self.state,
                                    )
                                    .map(WallpaperMessage::WallpaperLookup)
                            }),
                        (self.wallpaper_place.state.effective_pin(&self.state) == PinState::Pinned
                            && self.presence_of_wallpaper_place() == Presence::Listed)
                            .then(|| {
                                self.wallpaper_place
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        &self.lookup,
                                        &self.state,
                                    )
                                    .map(WallpaperMessage::WallpaperPlace)
                            }),
                        (self.wallpaper_article.state.effective_pin(&self.state)
                            == PinState::Pinned
                            && self.presence_of_wallpaper_article() == Presence::Listed)
                            .then(|| {
                                self.wallpaper_article
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        &self.lookup,
                                        &self.state,
                                    )
                                    .map(WallpaperMessage::WallpaperArticle)
                            }),
                        (self.wallpaper_photo.state.effective_pin(&self.state) == PinState::Pinned
                            && self.presence_of_wallpaper_photo() == Presence::Listed)
                            .then(|| {
                                self.wallpaper_photo
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        &self.lookup,
                                        &self.state,
                                    )
                                    .map(WallpaperMessage::WallpaperPhoto)
                            }),
                    ]
                    .into_iter()
                    .flatten(),
                ))
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: WallpaperMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<WallpaperMessage> {
        match message {
            WallpaperMessage::Lookup(delivery) => {
                self.lookup.receive_pushed(*delivery);
                NodeAction::None
            }
            WallpaperMessage::WallpaperLookup(message) => self
                .wallpaper_lookup
                .update(message, config, clock, &self.state)
                .map(WallpaperMessage::WallpaperLookup),
            WallpaperMessage::WallpaperPlace(message) => self
                .wallpaper_place
                .update(message, config, clock, &self.state)
                .map(WallpaperMessage::WallpaperPlace),
            WallpaperMessage::WallpaperArticle(message) => self
                .wallpaper_article
                .update(message, config, clock, &self.state)
                .map(WallpaperMessage::WallpaperArticle),
            WallpaperMessage::WallpaperPhoto(message) => self
                .wallpaper_photo
                .update(message, config, clock, &self.state)
                .map(WallpaperMessage::WallpaperPhoto),
            WallpaperMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            WallpaperMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<WallpaperMessage> {
        let StoredSecret::Present(unsplash_key) = &self.unsplash_key else {
            return Subscription::none();
        };
        let readers_live = [
            self.wallpaper_lookup.state.liveness(&self.state),
            self.wallpaper_place.state.liveness(&self.state),
            self.wallpaper_article.state.liveness(&self.state),
            self.wallpaper_photo.state.liveness(&self.state),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        if readers_live {
            self.system_bus
                .subscription(|bus| {
                    let subscription_key = unsplash_key.clone();
                    let unsplash_key = subscription_key.clone();
                    pushed_subscription::<Lookup>(OnBus {
                        bus,
                        inputs: unsplash_key,
                    })
                    .with(subscription_key)
                })
                .map(|(_unsplash_key, delivery)| WallpaperMessage::Lookup(Box::new(delivery)))
        } else {
            Subscription::none()
        }
    }
}

impl WallpaperGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Wallpaper.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let headline_name = self.wallpaper_lookup.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.wallpaper_lookup.name() => Some(
                self.wallpaper_lookup
                    .hover_card(config, clock, &self.lookup, &self.state),
            ),
            name if *name == self.wallpaper_place.name() => {
                Some(
                    self.wallpaper_place
                        .hover_card(config, clock, &self.lookup, &self.state),
                )
            }
            name if *name == self.wallpaper_article.name() => Some(
                self.wallpaper_article
                    .hover_card(config, clock, &self.lookup, &self.state),
            ),
            name if *name == self.wallpaper_photo.name() => {
                Some(
                    self.wallpaper_photo
                        .hover_card(config, clock, &self.lookup, &self.state),
                )
            }
            _ => None,
        }
    }
}
