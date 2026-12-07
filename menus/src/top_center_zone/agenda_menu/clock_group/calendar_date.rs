use std::{convert::Infallible, time::Duration};

use chrono::{DateTime, Datelike, Local, LocalResult, NaiveTime, Offset, TimeZone, Utc};
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{
    Element, Subscription,
    futures::{Stream, StreamExt, stream},
};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource, delivery_cadence_drivers::DeliveryCadence,
};
use sottomano_toml_config::Config;
use tokio::time::sleep;

use crate::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

const LOCAL_DATE_GLYPH: Phosphor = Phosphor::CalendarBlank(Weight::Regular);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalDate {
    pub at: DateTime<Local>,
}

impl SnapshotSource for LocalDate {
    type Error = Infallible;
    type StreamInputs = ();

    const NAME: &'static str = "Local date";

    fn snapshot_stream((): ()) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        stream::once(async {
            Ok(LocalDate {
                at: Clock::real().local(),
            })
        })
        .chain(stream::unfold((), |()| async {
            sleep(until_next_midnight(&Clock::real().local())).await;
            Some((
                Ok(LocalDate {
                    at: Clock::real().local(),
                }),
                (),
            ))
        }))
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
    }
}

fn until_next_midnight<Zone: TimeZone>(now: &DateTime<Zone>) -> Duration {
    let next_day_start = now
        .date_naive()
        .succ_opt()
        .expect("the calendar has a day after today")
        .and_time(NaiveTime::MIN);
    let next_midnight = match now.timezone().from_local_datetime(&next_day_start) {
        LocalResult::Single(midnight) | LocalResult::Ambiguous(midnight, _) => {
            midnight.with_timezone(&Utc)
        }
        LocalResult::None => now
            .offset()
            .fix()
            .from_local_datetime(&next_day_start)
            .single()
            .expect("a fixed offset maps every local time to one instant")
            .with_timezone(&Utc),
    };
    (next_midnight - now.with_timezone(&Utc))
        .to_std()
        .expect("the next midnight lies after now")
}

impl LocalDate {
    fn hover_card(&self) -> Vec<Section> {
        let local = self.at;
        vec![Section::new(
            "Calendar",
            dictionary_table([
                LabeledValue::new(
                    "Weekday",
                    ValueCell::Time {
                        at: local.with_timezone(&Utc),
                        format: LocalizedTimeFormat::Weekday,
                    },
                ),
                LabeledValue::new("Week", local.iso_week().week().to_string()),
                LabeledValue::new("Day of year", local.ordinal().to_string()),
            ]),
        )]
    }
}

pub struct CalendarDate {
    pub date: SubscribedSnapshot<LocalDate>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CalendarDateMessage {
    Date(SnapshotFetch<LocalDate>),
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
            panel_text(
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
                snapshot_subscription::<LocalDate>(()).map(CalendarDateMessage::Date)
            }
        }
    }
}

impl CardedNode for CalendarDate {
    fn name(&self) -> NodeName {
        NodeName::fixed(LocalDate::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = { self.date.sections_described_by(LocalDate::hover_card) };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
