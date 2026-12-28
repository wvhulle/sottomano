use std::{
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
    IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::wallpaper_indicators::WallpaperIndicatorKey,
};
use sottomano_system_readings::{Source, system_protocol_clients::dbus_desktop_buses::SystemBus};
use sottomano_toml_config::{Config, SecretPaths, secrets::StoredSecret};

use self::{
    article::WallpaperArticleLink,
    photo_credit::WallpaperPhoto,
    place::WallpaperPlaceName,
    wallpaper_lookup::{Lookup, WallpaperLookup, WallpaperLookupSource},
};

mod article;
mod photo_credit;
mod place;
pub mod wallpaper_lookup;

pub struct UnsplashWallpaperGroup {
    pub lookup: LatestSourceValue<WallpaperLookupSource>,
    pub unsplash_key: StoredSecret,
    pub indicators: ChildNodes<UnsplashWallpaperGroup>,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Clone, Copy)]
pub struct WallpaperInput<'parent> {
    pub lookup: &'parent LatestSourceValue<WallpaperLookupSource>,
}

#[derive(Debug, Clone)]
pub enum WallpaperMessage {
    Lookup(Box<Result<Lookup, <WallpaperLookupSource as Source>::SourceError>>),
    Indicator(KeyedChildEvent<WallpaperIndicatorKey, Infallible>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<WallpaperIndicatorKey, Infallible>> for WallpaperMessage {
    fn from(event: KeyedChildEvent<WallpaperIndicatorKey, Infallible>) -> Self {
        WallpaperMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for WallpaperMessage {
    fn from(message: NodeStateMessage) -> Self {
        WallpaperMessage::State(message)
    }
}

impl Index<WallpaperIndicatorKey> for UnsplashWallpaperGroup {
    type Output = dyn IndicatorNode<UnsplashWallpaperGroup>;

    fn index(&self, key: WallpaperIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for UnsplashWallpaperGroup {
    type ChildKey = WallpaperIndicatorKey;
    type Child = dyn IndicatorNode<UnsplashWallpaperGroup>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WallpaperInput<'parent>;
    type Message = WallpaperMessage;

    fn child_keys(&self) -> impl Iterator<Item = WallpaperIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for UnsplashWallpaperGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::UnsplashWallpaper.title())
    }
}

impl From<&SecretPaths> for UnsplashWallpaperGroup {
    fn from(secrets: &SecretPaths) -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::UnsplashWallpaper,
        ));
        Self {
            lookup: LatestSourceValue::keyed_by_secret(&secrets.unsplash_access_key),
            unsplash_key: secrets.unsplash_access_key.clone(),
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    WallpaperIndicatorKey::Lookup,
                    WallpaperLookup::default(),
                )
                .quiet(
                    &state,
                    WallpaperIndicatorKey::Place,
                    WallpaperPlaceName::default(),
                )
                .quiet(
                    &state,
                    WallpaperIndicatorKey::Article,
                    WallpaperArticleLink::default(),
                )
                .quiet(
                    &state,
                    WallpaperIndicatorKey::Photo,
                    WallpaperPhoto::default(),
                ),
            state,
            system_bus: BusLink::Connecting,
        }
    }
}

impl UnsplashWallpaperGroup {
    fn input(&self) -> WallpaperInput<'_> {
        WallpaperInput {
            lookup: &self.lookup,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, WallpaperMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, WallpaperMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Mountains(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: self.indicators.value(
                    WallpaperIndicatorKey::Lookup,
                    self.input(),
                    config,
                    clock,
                ),
                gestures: NodeGestures::default(),
            },
            self.input(),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> CardOffer {
        let headline = NodeName::Named(WallpaperIndicatorKey::Lookup.to_string().into());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(),
            config,
            clock,
        )
    }

    pub fn update(
        &mut self,
        message: WallpaperMessage,
        clock: Clock,
    ) -> NodeAction<WallpaperMessage> {
        match message {
            WallpaperMessage::Lookup(delivery) => {
                self.lookup.receive(*delivery, clock);
                NodeAction::None
            }
            WallpaperMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => self
                .indicators
                .child_state_changed(key, message, &self.state),
            WallpaperMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<WallpaperMessage> {
        let StoredSecret::Present(unsplash_key) = &self.unsplash_key else {
            return Subscription::none();
        };
        match self
            .indicators
            .liveness_among(self.child_keys(), &self.state)
        {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(WallpaperLookupSource {
                        system_bus,
                        key_file: unsplash_key.clone(),
                    })
                })
                .map(|delivery| WallpaperMessage::Lookup(Box::new(delivery))),
        }
    }
}
