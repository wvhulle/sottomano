use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    future::{Future, ready},
    ops::Index,
    time::Duration,
};

use chrono::{DateTime, Datelike, Local, Utc};
use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, Subscription, futures::Stream};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::themed_text::panel_figures,
};
use sottomano_system_readings::{
    PollAlignment, PolledSource, ReadCadence, Source, source_loops::poll_loop,
};
use sottomano_toml_config::Config;

use super::{ClockGroup, ClockIndicatorMessage};

const LOCAL_DATE_GLYPH: Phosphor = Phosphor::CalendarBlank(Weight::Regular);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalDate {
    pub at: DateTime<Local>,
}

#[derive(Debug, Clone, Hash)]
pub struct LocalDateSource;

impl Source for LocalDateSource {
    type Value = LocalDate;
    type SourceError = Infallible;

    const NAME: &'static str = "Local date";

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

const DATE_CHECK_PERIOD: Duration = Duration::from_mins(1);

impl PolledSource for LocalDateSource {
    const POLL_PERIOD: Duration = DATE_CHECK_PERIOD;
    const POLL_ALIGNMENT: PollAlignment = PollAlignment::WallClock;

    type PollState = ();

    fn poll(
        &self,
        _poll_state: &mut (),
    ) -> impl Future<Output = Result<LocalDate, Self::SourceError>> + Send {
        ready(Ok(LocalDate {
            at: Clock::real().local(),
        }))
    }
}

impl From<&LocalDate> for SectionBody {
    fn from(local_date: &LocalDate) -> Self {
        let local = local_date.at;
        SectionBody::from(dictionary_table([
            LabeledValue::new(
                "Weekday",
                ValueCell::Time {
                    at: local.with_timezone(&Utc),
                    format: LocalizedTimeFormat::Weekday,
                },
            ),
            LabeledValue::new("Week", local.iso_week().week().to_string()),
            LabeledValue::new("Day of year", local.ordinal().to_string()),
        ]))
    }
}

pub struct CalendarDate {
    pub state: ChildState,
    pub date: LatestSourceValue<LocalDateSource>,
    pub sections: BTreeMap<CalendarDateSection, SectionNode<CalendarDate>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CalendarDateSection {
    Reading,
}

impl Default for CalendarDate {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            date: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                CalendarDateSection::Reading,
                SectionNode::<CalendarDate>::listed(
                    LocalDateSource::NAME,
                    |node, _input, _config, _clock| {
                        node.date.section(|reading| SectionBody::from(reading))
                    },
                ),
            )]),
        }
    }
}

impl Display for CalendarDate {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(LocalDateSource::NAME)
    }
}

impl Index<CalendarDateSection> for CalendarDate {
    type Output = SectionNode<CalendarDate>;

    fn index(&self, section: CalendarDateSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CalendarDate {
    type ChildKey = CalendarDateSection;
    type Child = SectionNode<CalendarDate>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ();
    type Message = ClockIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CalendarDateSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ClockGroup> for CalendarDate {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ClockIndicatorMessage> {
        IconGlyph::from(LOCAL_DATE_GLYPH).view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ClockIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.date).view(config, |reading| {
            panel_figures(
                &config.theme.font,
                LocalizedTimeFormat::Date.format(&reading.at, config.calendar.locale),
            )
            .into()
        }))
    }

    fn update(
        &mut self,
        message: ClockIndicatorMessage,
        _input: (),
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ClockIndicatorMessage>> {
        if let ClockIndicatorMessage::Date(delivery) = message {
            self.date.receive(delivery, clock);
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        _input: (),
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<ClockIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                source_subscription(LocalDateSource).map(ClockIndicatorMessage::Date)
            }
        }
    }
}
