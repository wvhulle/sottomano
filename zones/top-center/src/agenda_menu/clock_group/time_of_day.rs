use std::{
    convert::Infallible,
    future::{Future, ready},
    time::Duration,
};

use chrono::{DateTime, Local};
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, futures::Stream};
use sottomano_panel_nodes::group_indicators::{
    indicator_controls::IndicatorPinning,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_figures},
};
use sottomano_system_readings::{
    PollAlignment, PolledSource, ReadCadence, Source, source_loops::poll_loop,
};
use sottomano_toml_config::{Config, panel_pin_setting::PanelPinSetting};

use super::TICK;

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
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum TimeOfDayMessage {
    Time(Result<LocalTime, <LocalTimeSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for TimeOfDayMessage {
    fn from(message: NodeStateMessage) -> Self {
        TimeOfDayMessage::State(message)
    }
}

impl TimeOfDay {
    fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, TimeOfDayMessage> {
        NodeValue::from(&self.time).view(config, |time| {
            panel_figures(
                &config.theme.font,
                LocalizedTimeFormat::TimeOfDay.format(&time.at, config.calendar.locale),
            )
            .into()
        })
    }
}

impl PanelNode for TimeOfDay {
    type Message = TimeOfDayMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, TimeOfDayMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, TimeOfDayMessage> {
            IconGlyph::from(LOCAL_TIME_GLYPH).view(config.theme.font.icon_size_px, text_color)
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
        message: TimeOfDayMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<TimeOfDayMessage> {
        self.state.pinning = local_time_pinning(config);
        match message {
            TimeOfDayMessage::Time(delivery) => {
                self.time.receive(delivery, clock);
                NodeAction::None
            }
            TimeOfDayMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<TimeOfDayMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                source_subscription(LocalTimeSource).map(TimeOfDayMessage::Time)
            }
        }
    }
}

impl CardedNode for TimeOfDay {
    fn name(&self) -> NodeName {
        NodeName::fixed(LocalTimeSource::NAME)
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
