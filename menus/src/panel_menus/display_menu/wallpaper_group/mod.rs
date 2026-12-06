use sottomano_surfaces::indicator_group_identity::{IndicatorGroupIdentity, NodeName};
use sottomano_toml_config::Config;

use self::{
    article::WallpaperArticleLink, photo_credit::WallpaperPhoto, place::WallpaperPlaceName,
    wallpaper_lookup::WallpaperLookup,
};
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
};

mod article;
mod photo_credit;
mod place;
pub mod wallpaper_lookup;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    system_protocol_clients::dbus_desktop_buses::{DesktopBuses, OnBus},
};
use sottomano_toml_config::{SecretPaths, secrets::StoredSecret};

use self::wallpaper_lookup::Lookup;
use crate::group_indicators::subscribed_snapshot::SubscribedSnapshot;

pub struct WallpaperGroup {
    lookup: SubscribedSnapshot<Lookup>,
    unsplash_key: StoredSecret,
}

#[derive(Debug)]
pub enum WallpaperMessage {
    Lookup(Box<SnapshotDelivery<Lookup>>),
}

impl WallpaperGroup {
    #[must_use]
    pub fn new(secrets: &SecretPaths) -> Self {
        Self {
            lookup: SubscribedSnapshot::default(),
            unsplash_key: secrets.unsplash_access_key.clone(),
        }
    }

    pub fn subscription(&self, buses: Option<&DesktopBuses>) -> Subscription<WallpaperMessage> {
        let StoredSecret::Present(unsplash_key) = &self.unsplash_key else {
            return Subscription::none();
        };
        let Some(buses) = buses else {
            return Subscription::none();
        };
        snapshot_subscription::<Lookup>(OnBus {
            buses: buses.clone(),
            inputs: unsplash_key.clone(),
        })
        .map(|sample| WallpaperMessage::Lookup(Box::new(sample)))
    }

    pub fn update(&mut self, message: WallpaperMessage, clock: Clock) -> Task<WallpaperMessage> {
        let WallpaperMessage::Lookup(delivery) = message;
        self.lookup.receive(*delivery, clock);
        Task::none()
    }
}

impl<'model> PanelNode<'model> for &'model WallpaperGroup {
    type Message = WallpaperMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Wallpaper.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Mountains(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let wallpaper = *self;
        vec![
            ErasedIndicator(WallpaperLookup { wallpaper }).into(),
            ErasedIndicator(WallpaperPlaceName { wallpaper }).into(),
            ErasedIndicator(WallpaperArticleLink { wallpaper }).into(),
            ErasedIndicator(WallpaperPhoto { wallpaper }).into(),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for &'model WallpaperGroup {
    type Headline = ErasedIndicator<WallpaperLookup<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Wallpaper)
    }

    fn headline(&self) -> ErasedIndicator<WallpaperLookup<'model>> {
        ErasedIndicator(WallpaperLookup { wallpaper: self })
    }
}
