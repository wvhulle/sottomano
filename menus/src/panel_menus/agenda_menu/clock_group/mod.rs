use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_system_readings::SnapshotSource;
use sottomano_toml_config::Config;

use self::{
    local_date_row::LocalDateRow, local_time_row::LocalTimeRow, zone_time_row::ZoneTimeRow,
};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
            source_node::SourceNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};

mod local_date_row;
pub(crate) mod local_time_row;
mod zone_time_row;

use std::time::Duration;

use chrono_tz::Tz;
use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::SnapshotDelivery;

use self::{
    local_date_row::LocalDate,
    local_time_row::{LOCAL_TIME_GLYPH, LocalTime},
    zone_time_row::ZoneTime,
};
use crate::{
    group_indicators::subscribed_snapshot::SubscribedSnapshot,
    panel_menus::menu_routing::PanelMenusMessage,
};

pub const TICK: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClockSource {
    LocalTime,
    LocalDate,
    ZoneTime(Tz),
}

#[derive(Debug, Clone, Copy)]
pub enum ClockInteraction {
    Refresh(ClockSource),
}

#[derive(Default)]
pub struct ClockGroup {
    time: SubscribedSnapshot<LocalTime>,
    date: SubscribedSnapshot<LocalDate>,
    zone_times: Vec<(Tz, SubscribedSnapshot<ZoneTime>)>,
}

#[derive(Debug)]
pub enum ClockMessage {
    Time(SnapshotDelivery<LocalTime>),
    Date(SnapshotDelivery<LocalDate>),
    Zone(Tz, SnapshotDelivery<ZoneTime>),
}

impl ClockGroup {
    pub fn update(&mut self, message: ClockMessage, clock: Clock) -> Task<ClockMessage> {
        match message {
            ClockMessage::Time(sample) => self.time.receive(sample, clock),
            ClockMessage::Date(sample) => self.date.receive(sample, clock),
            ClockMessage::Zone(zone, sample) => {
                self.zone_time_mut(zone).receive(sample, clock);
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: ClockInteraction) -> Task<ClockMessage> {
        match interaction {
            ClockInteraction::Refresh(source) => Self::refresh(source),
        }
    }

    pub fn subscription(&self) -> Subscription<ClockMessage> {
        Subscription::batch([
            snapshot_subscription::<LocalTime>(()).map(ClockMessage::Time),
            snapshot_subscription::<LocalDate>(()).map(ClockMessage::Date),
        ])
    }

    fn refresh(source: ClockSource) -> Task<ClockMessage> {
        match source {
            ClockSource::LocalTime => first_delivery::<LocalTime>(()).map(ClockMessage::Time),
            ClockSource::LocalDate => first_delivery::<LocalDate>(()).map(ClockMessage::Date),
            ClockSource::ZoneTime(zone) => {
                first_delivery::<ZoneTime>(zone).map(move |sample| ClockMessage::Zone(zone, sample))
            }
        }
    }

    fn zone_time_mut(&mut self, zone: Tz) -> &mut SubscribedSnapshot<ZoneTime> {
        let position = self
            .zone_times
            .iter()
            .position(|(known, _)| *known == zone)
            .unwrap_or_else(|| {
                self.zone_times.push((zone, SubscribedSnapshot::default()));
                self.zone_times.len() - 1
            });
        &mut self.zone_times[position].1
    }
}

#[derive(Clone, Copy)]
pub struct ClockGroupNode<'model> {
    pub clock_group: &'model ClockGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> ClockGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Clock)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::Clock.title())
    }

    fn header(&self, clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::Clock,
            self.clock_group
                .wired_local_time_indicator(self.clock_group.time.indicator(
                    |_| LocalTime::indicator(clock, self.config.calendar.locale),
                    LOCAL_TIME_GLYPH.into(),
                ))
                .with_headline_glyph(Phosphor::Watch(Weight::Regular).into()),
        )
    }
}

impl<'model> PanelNode<'model> for ClockGroupNode<'model> {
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
        let clock_group = self.clock_group;
        let local_time = &self.config.panel_menus.agenda.clock.local_time;
        let locale = self.config.calendar.locale;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        clock_group
            .local_time_rows(local_time, clock, locale)
            .into_iter()
            .map(|indicator| Box::new(LocalTimeRow { group, indicator }) as BoxedNode<'model>)
            .chain(
                clock_group
                    .local_date_rows(clock, locale)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(LocalDateRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                clock_group
                    .zone_time_listings(clock, locale)
                    .into_iter()
                    .flatten()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(ZoneTimeRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain([Box::new(SourceNode {
                key: NodeKey::Source {
                    owner: Box::new(self.key()),
                    source: ZoneTime::NAME,
                },
                liveness: Liveness::Pinned,
                subscribe: move || {
                    Subscription::batch(group.config.calendar.other_time_zones.iter().map(|zone| {
                        snapshot_subscription::<ZoneTime>(*zone)
                            .with(*zone)
                            .map(|(zone, sample)| ClockMessage::Zone(zone, sample))
                    }))
                    .map(PanelMenusMessage::from)
                },
            }) as BoxedNode<'model>])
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
