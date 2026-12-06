mod location_row;
use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_toml_config::Config;

use self::location_row::LocationRow;
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};
mod estimate_indicator;
mod place_indicator;
mod radio_indicator;
mod updates_indicator;

use std::iter::once;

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

use crate::group_indicators::{
    group_indicator::GroupIndicator, subscribed_snapshot::SubscribedSnapshot,
};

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

    fn location_indicators<'view>(
        &'view self,
        location: &'view Location,
    ) -> Vec<GroupIndicator<'view>> {
        once(self.place_row(location))
            .chain(self.estimate_rows(location))
            .chain(self.radio_rows(location))
            .chain(once(self.updates_row(location)))
            .map(|row| row.refreshed_by(LocationInteraction::LookUpAgain))
            .collect()
    }
}

#[derive(Clone, Copy)]
pub struct LocationGroupNode<'model> {
    pub location_group: &'model LocationGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> LocationGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Location)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::Location.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::Location,
            GroupIndicator::glyph_only(IndicatorGroupFamily::Location.title(), LOCATION_GLYPH),
        )
    }
}

impl<'model> PanelNode<'model> for LocationGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let location_group = self.location_group;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        location_group
            .location
            .indicator_rows(
                |location| location_group.location_indicators(location),
                LOCATION_GLYPH,
            )
            .into_iter()
            .map(|location_row| location_row.refreshed_by(LocationInteraction::LookUpAgain))
            .into_iter()
            .map(|indicator| Box::new(LocationRow { group, indicator }) as BoxedNode<'model>)
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
