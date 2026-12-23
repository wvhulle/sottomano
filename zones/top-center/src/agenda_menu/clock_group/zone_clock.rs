use std::{
    cmp::Ordering,
    convert::Infallible,
    future::{Future, ready},
    time::Duration,
};

use chrono::{DateTime, Local, Offset, TimeDelta, Utc};
use chrono_tz::Tz;
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, futures::Stream};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_figures},
};
use sottomano_system_readings::{
    PollAlignment, PolledSource, ReadCadence, Source, source_loops::poll_loop,
};
use sottomano_toml_config::Config;

use super::TICK;

const ZONE_TIME_GLYPH: Phosphor = Phosphor::GlobeHemisphereWest(Weight::Regular);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneTime {
    pub time_zone: Tz,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, Hash)]
pub struct ZoneTimeSource {
    pub zone: Tz,
}

impl Source for ZoneTimeSource {
    type Value = ZoneTime;
    type SourceError = Infallible;

    const NAME: &'static str = "Zone time";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for ZoneTimeSource {
    const POLL_PERIOD: Duration = TICK;
    const POLL_ALIGNMENT: PollAlignment = PollAlignment::WallClock;

    type PollState = ();

    fn poll(
        &self,
        _poll_state: &mut (),
    ) -> impl Future<Output = Result<ZoneTime, Self::SourceError>> + Send {
        let zone = &self.zone;
        ready(Ok(ZoneTime {
            time_zone: *zone,
            at: Clock::real().utc(),
        }))
    }
}

impl ZoneTime {
    fn there(self) -> DateTime<Tz> {
        self.at.with_timezone(&self.time_zone)
    }

    fn here(self) -> DateTime<Local> {
        self.at.with_timezone(&Local)
    }

    fn seconds_ahead_of_local(self) -> i32 {
        self.there().offset().fix().local_minus_utc() - self.here().offset().local_minus_utc()
    }

    fn day_relative_to_local(self) -> &'static str {
        match self.there().date_naive().cmp(&self.here().date_naive()) {
            Ordering::Less => "Previous day",
            Ordering::Equal => "Same day",
            Ordering::Greater => "Next day",
        }
    }
}

impl From<&ZoneTime> for SectionBody {
    fn from(zone_time: &ZoneTime) -> Self {
        let there = zone_time.there();
        SectionBody::from(dictionary_table([
            LabeledValue::new("Zone", zone_time.time_zone.name().to_owned()),
            LabeledValue::new("Abbreviation", there.format("%Z").to_string()),
            LabeledValue::new("UTC offset", there.format("%:z").to_string()),
            LabeledValue::new("Day", zone_time.day_relative_to_local().to_owned()),
            LabeledValue::new(
                "Offset from local",
                ValueCell::SignedDuration(TimeDelta::seconds(i64::from(
                    zone_time.seconds_ahead_of_local(),
                ))),
            ),
        ]))
    }
}

fn city_name(zone: Tz) -> String {
    zone.name()
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .replace('_', " ")
}

pub(super) fn zone_clock_name(zone: Tz) -> NodeName {
    NodeName::Named(city_name(zone).into())
}

pub struct ZoneClock {
    pub zone: Tz,
    pub time: LatestSourceValue<ZoneTimeSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum ZoneClockMessage {
    Time(Result<ZoneTime, <ZoneTimeSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ZoneClockMessage {
    fn from(message: NodeStateMessage) -> Self {
        ZoneClockMessage::State(message)
    }
}

impl ZoneClock {
    fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, ZoneClockMessage> {
        NodeValue::from(&self.time).view(config, |zone_time| {
            panel_figures(
                &config.theme.font,
                LocalizedTimeFormat::TimeOfDay
                    .format_in_own_zone(&zone_time.there(), config.calendar.locale),
            )
            .into()
        })
    }
}

impl PanelNode for ZoneClock {
    type Message = ZoneClockMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ZoneClockMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, ZoneClockMessage> {
            IconGlyph::from(ZONE_TIME_GLYPH).view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(self.value_view(config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: ZoneClockMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ZoneClockMessage> {
        match message {
            ZoneClockMessage::Time(delivery) => {
                self.time.receive(delivery, clock);
                NodeAction::None
            }
            ZoneClockMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for ZoneClock {
    fn name(&self) -> NodeName {
        zone_clock_name(self.zone)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = self.time.section(|snapshot| SectionBody::from(snapshot));
        self.gestures(config, from_parent).hover_card([sections])
    }
}
