use std::marker::PhantomData;

use sottomano_surfaces::{
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::Config;

use self::{
    estimate_accuracy::EstimateAccuracy, location_updates::LocationUpdates, place::PlaceFix,
    radio_estimate::RadioEstimate,
};
use crate::group_indicators::{
    glyph_headline::GlyphHeadline,
    indicator_drawing::NodeIcon,
    panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode, Refresh},
    source_placeholder::SourcePlaceholder,
};

mod estimate_accuracy;
mod location_updates;
mod place;
mod radio_estimate;

use iced::{Subscription, Task, futures::SinkExt};
use situo_client::{LocationRequest, LocationRequests};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{SnapshotDelivery, weather::situo_location_fix::Location};

use crate::group_indicators::subscribed_snapshot::SubscribedSnapshot;

const LOCATION_GLYPH: IconGlyph = IconGlyph::Phosphor(Phosphor::MapPin(Weight::Regular));

#[derive(Debug, Clone, Copy)]
pub enum LocationInteraction {
    LookUpAgain,
}

#[derive(Debug)]
pub enum LocationMessage {
    Location(SnapshotDelivery<Location>),
}

#[derive(Default)]
pub struct LocationGroup {
    location: SubscribedSnapshot<Location>,
}

impl LocationGroup {
    pub fn subscription(&self) -> Subscription<LocationMessage> {
        snapshot_subscription::<Location>(()).map(LocationMessage::Location)
    }

    pub fn update(&mut self, message: LocationMessage, clock: Clock) -> Task<LocationMessage> {
        let LocationMessage::Location(delivery) = message;
        self.location.receive(delivery, clock);
        Task::none()
    }

    pub fn interact(&mut self, interaction: LocationInteraction) -> Task<LocationMessage> {
        match interaction {
            LocationInteraction::LookUpAgain => {
                logged_failure_task("request a situo lookup".to_owned(), async {
                    LocationRequests::default()
                        .send(LocationRequest::LookUpAgain)
                        .await
                })
            }
        }
    }
}

impl<'model> PanelNode<'model> for &'model LocationGroup {
    type Message = LocationMessage;
    type Interaction = LocationInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Location.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(LOCATION_GLYPH)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let location_group = *self;
        vec![
            ErasedIndicator(SourcePlaceholder {
                snapshot: &location_group.location,
                glyph: LOCATION_GLYPH,
                refresh: Refresh::Interaction(LocationInteraction::LookUpAgain.into()),
                source: PhantomData,
            })
            .into(),
            ErasedIndicator(PlaceFix { location_group }).into(),
            ErasedIndicator(EstimateAccuracy { location_group }).into(),
            ErasedIndicator(RadioEstimate { location_group }).into(),
            ErasedIndicator(LocationUpdates { location_group }).into(),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for &'model LocationGroup {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Location)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::Location.title()),
            status: StatusLook::default(),
        })
    }
}
