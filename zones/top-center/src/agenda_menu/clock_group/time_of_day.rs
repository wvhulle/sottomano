use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    future::{Future, ready},
    time::Duration,
};

use chrono::{DateTime, Local};
use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, Subscription, futures::Stream};
use sottomano_panel_nodes::group_indicators::{
    indicator_controls::IndicatorPinning,
    node_tree::{
        ChildEvent, ChildState, IndexedIndicator, IndicatorNode, IndicatorState, Liveness,
        NodeAction, NodeValue, PressStates, SectionNode,
    },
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
        value_cells::LabeledValue,
    },
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::themed_text::panel_figures,
};
use sottomano_system_readings::{
    PollAlignment, PolledSource, ReadCadence, Source, source_loops::poll_loop,
};
use sottomano_toml_config::{Config, panel_pin_setting::PanelPinSetting};

use super::{ClockGroup, ClockIndicatorMessage, TICK};

const LOCAL_TIME_PIN_SETTING: &str = "panel_menus.agenda.clock.local_time.pin";

pub(super) const LOCAL_TIME_GLYPH: Phosphor = Phosphor::Clock(Weight::Regular);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub at: DateTime<Local>,
}

#[derive(Debug, Clone, Hash)]
pub struct LocalTimeSource;

impl Source for LocalTimeSource {
    type Value = LocalTime;
    type SourceError = Infallible;

    const NAME: &'static str = "Local time";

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

impl PolledSource for LocalTimeSource {
    const POLL_PERIOD: Duration = TICK;
    const POLL_ALIGNMENT: PollAlignment = PollAlignment::WallClock;

    type PollState = ();

    fn poll(
        &self,
        _poll_state: &mut (),
    ) -> impl Future<Output = Result<LocalTime, Self::SourceError>> + Send {
        ready(Ok(LocalTime {
            at: Clock::real().local(),
        }))
    }
}

impl From<&LocalTime> for SectionBody {
    fn from(local_time: &LocalTime) -> Self {
        SectionBody::from(dictionary_table([
            LabeledValue::new("UTC offset", local_time.at.format("%:z").to_string()),
            LabeledValue::new("Unix time", local_time.at.timestamp().to_string()),
        ]))
    }
}

pub(super) fn local_time_pinning(config: &Config) -> IndicatorPinning {
    match config.panel_menus.agenda.clock.local_time.pin {
        PanelPinSetting::Forced => IndicatorPinning::ForcedByConfig {
            setting_path: LOCAL_TIME_PIN_SETTING,
        },
        PanelPinSetting::Free => IndicatorPinning::Pinnable,
    }
}

pub struct TimeOfDay {
    pub time: LatestSourceValue<LocalTimeSource>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimeOfDaySection {
    Reading,
}

#[must_use]
pub fn time_of_day_indicator() -> IndexedIndicator<TimeOfDay, TimeOfDaySection, (), ClockGroup> {
    IndexedIndicator {
        node: TimeOfDay {
            time: LatestSourceValue::default(),
        },
        sections: BTreeMap::from([(
            TimeOfDaySection::Reading,
            SectionNode::<TimeOfDay, ClockGroup>::listed(
                LocalTimeSource::NAME,
                |node, _input, _config, _clock| {
                    node.time.section(|reading| SectionBody::from(reading))
                },
            ),
        )]),
        press_states: PressStates::default(),
    }
}

impl Display for TimeOfDay {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(LocalTimeSource::NAME)
    }
}

impl IndicatorNode<ClockGroup> for TimeOfDay {
    fn icon<'node>(
        &'node self,
        _input: (),
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ClockIndicatorMessage> {
        IconGlyph::from(LOCAL_TIME_GLYPH).view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: (),
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ClockIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.time).view(config, |reading| {
            panel_figures(
                &config.theme.font,
                LocalizedTimeFormat::TimeOfDay.format(&reading.at, config.calendar.locale),
            )
            .into()
        }))
    }

    fn update(
        &mut self,
        message: ClockIndicatorMessage,
        _input: (),
        _state: &mut ChildState,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ClockIndicatorMessage>> {
        if let ClockIndicatorMessage::Time(delivery) = message {
            self.time.receive(delivery, clock);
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
                source_subscription(LocalTimeSource).map(ClockIndicatorMessage::Time)
            }
        }
    }
}
