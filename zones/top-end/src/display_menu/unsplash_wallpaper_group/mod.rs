use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState,
    IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures,
    NodeStateMessage, group_state_changed, indicator_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::wallpaper_indicators::WallpaperIndicatorKey,
    menu_handles::menu_group_keys::DisplayGroupKey,
};
use sottomano_system_readings::{Source, system_protocol_clients::dbus_desktop_buses::SystemBus};
use sottomano_toml_config::{Config, SecretPaths, secrets::StoredSecret};

use self::{
    article::WallpaperArticleLink,
    photo_credit::WallpaperPhoto,
    place::WallpaperPlaceName,
    wallpaper_lookup::{Lookup, WallpaperLookup, WallpaperLookupSource},
};
use crate::display_menu::{DisplayInput, DisplayMenu, menu_routing::DisplayMenuMessage};

mod article;
mod photo_credit;
mod place;
pub mod wallpaper_lookup;

pub struct UnsplashWallpaperGroup {
    pub lookup: LatestSourceValue<WallpaperLookupSource>,
    pub unsplash_key: StoredSecret,
    pub indicators: BTreeMap<WallpaperIndicatorKey, Box<dyn IndicatorNode<UnsplashWallpaperGroup>>>,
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for UnsplashWallpaperGroup {
    type ChildKey = WallpaperIndicatorKey;
    type Child = dyn IndicatorNode<UnsplashWallpaperGroup>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WallpaperInput<'parent>;
    type Message = WallpaperMessage;

    fn child_keys(&self) -> impl Iterator<Item = WallpaperIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for UnsplashWallpaperGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::UnsplashWallpaper.title())
    }
}

impl From<&SecretPaths> for UnsplashWallpaperGroup {
    fn from(secrets: &SecretPaths) -> Self {
        let state = GroupState::default();
        Self {
            lookup: LatestSourceValue::keyed_by_secret(&secrets.unsplash_access_key),
            unsplash_key: secrets.unsplash_access_key.clone(),
            indicators: {
                let indicators: [(
                    WallpaperIndicatorKey,
                    Box<dyn IndicatorNode<UnsplashWallpaperGroup>>,
                ); 4] = [
                    (
                        WallpaperIndicatorKey::Lookup,
                        Box::new(WallpaperLookup::default()),
                    ),
                    (
                        WallpaperIndicatorKey::Place,
                        Box::new(WallpaperPlaceName::default()),
                    ),
                    (
                        WallpaperIndicatorKey::Article,
                        Box::new(WallpaperArticleLink::default()),
                    ),
                    (
                        WallpaperIndicatorKey::Photo,
                        Box::new(WallpaperPhoto::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            state,
            system_bus: BusLink::Connecting,
        }
    }
}

impl GroupNode for UnsplashWallpaperGroup {
    type Parent = DisplayMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, _input: DisplayInput<'node>) -> WallpaperInput<'node> {
        WallpaperInput {
            lookup: &self.lookup,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Mountains(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        input: DisplayInput<'node>,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: self[WallpaperIndicatorKey::Lookup].headline_value(
                WallpaperIndicatorKey::Lookup,
                self.child_input(input),
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: DisplayInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[WallpaperIndicatorKey::Lookup].hover_card(self.child_input(input), config, clock)
    }

    fn update(
        &mut self,
        group_key: &DisplayGroupKey,
        message: WallpaperMessage,
        _input: DisplayInput<'_>,
        _config: &Config,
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
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            WallpaperMessage::State(message) => {
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: DisplayInput<'_>,
        _config: &Config,
    ) -> Subscription<WallpaperMessage> {
        let StoredSecret::Present(unsplash_key) = &self.unsplash_key else {
            return Subscription::none();
        };
        match self.liveness_among(self.child_keys(), &self.state) {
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

impl From<KeyedGroupMessage<DisplayGroupKey, WallpaperMessage>> for DisplayMenuMessage {
    fn from(keyed: KeyedGroupMessage<DisplayGroupKey, WallpaperMessage>) -> Self {
        DisplayMenuMessage::Wallpaper(keyed.message)
    }
}

impl TryFrom<DisplayMenuMessage> for WallpaperMessage {
    type Error = DisplayMenuMessage;

    fn try_from(message: DisplayMenuMessage) -> Result<Self, DisplayMenuMessage> {
        match message {
            DisplayMenuMessage::Wallpaper(message) => Ok(message),
            other => Err(other),
        }
    }
}
