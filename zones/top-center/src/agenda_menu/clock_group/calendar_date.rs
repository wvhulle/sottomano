use std::{
    convert::Infallible,
    future::{Future, ready},
    time::Duration,
};

use chrono::{DateTime, Datelike, Local, Utc};
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, futures::Stream};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage,
    NodeValue, PanelItem, PanelNode,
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
    pub date: LatestSourceValue<LocalDateSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CalendarDateMessage {
    Date(Result<LocalDate, <LocalDateSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CalendarDateMessage {
    fn from(message: NodeStateMessage) -> Self {
        CalendarDateMessage::State(message)
    }
}

impl CalendarDate {
    fn value_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, CalendarDateMessage> {
        NodeValue::from(&self.date).view(config, |date| {
            panel_figures(
                &config.theme.font,
                LocalizedTimeFormat::Date.format(&date.at, config.calendar.locale),
            )
            .into()
        })
    }
}

impl PanelNode for CalendarDate {
    type Message = CalendarDateMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CalendarDateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, CalendarDateMessage> {
            IconGlyph::from(LOCAL_DATE_GLYPH).view(config.theme.font.icon_size_px, text_color)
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
        message: CalendarDateMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CalendarDateMessage> {
        match message {
            CalendarDateMessage::Date(delivery) => {
                self.date.receive(delivery, clock);
                NodeAction::None
            }
            CalendarDateMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<CalendarDateMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                source_subscription(LocalDateSource).map(CalendarDateMessage::Date)
            }
        }
    }
}

impl CardedNode for CalendarDate {
    fn name(&self) -> NodeName {
        NodeName::fixed(LocalDateSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = self.date.section(|snapshot| SectionBody::from(snapshot));
        self.gestures(config, from_parent).hover_card([sections])
    }
}
