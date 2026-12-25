use std::{fmt::Write, num::NonZeroUsize};

use chrono::{DateTime, Local, Locale, NaiveDate};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, alignment::Horizontal};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, headed_grouped_table,
            shown_hover_card::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{
        localized_durations::{relative_day_word, relative_moment_text},
        localized_time::LocalizedTimeFormat,
    },
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    caldav_tasks_events::{
        agenda_moment_zones::AgendaMoment,
        caldav_event_query::{EventPhase, UpcomingEvent},
        caldav_server_provider::CaldavProvider,
        caldav_upcoming_events::{CalendarAppLink, UpcomingEventList, UpcomingEventListSource},
        nextcloud_web_links::NextcloudWebRoot,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

struct EventRow<'snapshot> {
    event: &'snapshot UpcomingEvent,
    provider: &'snapshot CaldavProvider,
}

impl EventRow<'_> {
    fn starts_on(&self) -> NaiveDate {
        self.event.start.starts_at().date_naive()
    }
}

impl From<&EventRow<'_>> for TableRecord<3> {
    fn from(event_row: &EventRow<'_>) -> Self {
        let details_link = event_row
            .provider
            .nextcloud_web_root()
            .and_then(|nextcloud| nextcloud.event_details(event_row.event));
        let title = match details_link {
            Some(url) => linked_title(&event_row.event.summary, url),
            None => event_row.event.summary.as_str().into(),
        };
        TableRecord::with_cells(
            title,
            [
                event_date_cell(event_row.event.start),
                event_time_cell(event_row.event.start),
                if event_row.event.location.is_empty() {
                    ValueCell::Blank
                } else {
                    ValueCell::from(event_row.event.location.clone())
                },
            ],
        )
    }
}

pub(super) fn event_date_cell(start: AgendaMoment) -> ValueCell {
    ValueCell::Time {
        at: start.starts_at().to_utc(),
        format: LocalizedTimeFormat::WeekdayDate,
    }
}

pub(super) fn event_time_cell(start: AgendaMoment) -> ValueCell {
    match start {
        AgendaMoment::AllDay(_) => ValueCell::Blank,
        AgendaMoment::Floating(_) | AgendaMoment::Zoned(_) => ValueCell::Time {
            at: start.starts_at().to_utc(),
            format: LocalizedTimeFormat::HourAndMinute,
        },
    }
}

pub(super) fn linked_title(title: &str, url: String) -> ValueCell {
    ValueCell::Link {
        label: title.to_owned(),
        url,
    }
}

fn calendar_count_caption(calendar_count: usize) -> String {
    format!("{calendar_count} calendars over CalDAV.")
}

pub(super) fn nextcloud_app_link(
    app_label: &str,
    provider: &CaldavProvider,
    app_url: fn(&NextcloudWebRoot) -> String,
) -> Option<LabeledValue> {
    provider.nextcloud_web_root().map(|nextcloud| {
        LabeledValue::new(
            "Nextcloud",
            ValueCell::BrandedLink {
                label: app_label.to_owned(),
                url: app_url(nextcloud),
                glyph: SimpleIcon::Nextcloud.into(),
            },
        )
    })
}

fn empty_agenda_label(failed_subscription_names: &[String]) -> String {
    if failed_subscription_names.is_empty() {
        "No upcoming events".to_owned()
    } else {
        format!("{} unavailable", failed_subscription_names.join(", "))
    }
}

fn starts_label(start: AgendaMoment, now: DateTime<Local>, locale: Locale) -> String {
    let begins = start.starts_at();
    if begins <= now {
        return relative_moment_text(now.to_utc(), now.to_utc(), locale);
    }
    let day_offset = (begins.date_naive() - now.date_naive()).num_days();
    if day_offset == 0 && !matches!(start, AgendaMoment::AllDay(_)) {
        return LocalizedTimeFormat::HourAndMinute.format(&begins, locale);
    }
    relative_day_word(day_offset, locale)
        .unwrap_or_else(|| LocalizedTimeFormat::AbbreviatedWeekday.format(&begins, locale))
}

pub const UPCOMING_EVENT_LIST_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::CalendarDots(Weight::Regular));

fn upcoming_events_label(
    upcoming_events: &UpcomingEventList,
    clock: Clock,
    locale: Locale,
) -> String {
    let now = clock.local();

    match upcoming_events.next_event(now) {
        Some(event) => starts_label(event.start, now, locale),
        None => empty_agenda_label(&upcoming_events.failed_subscription_names),
    }
}

fn upcoming_events_state(upcoming_events: &UpcomingEventList, clock: Clock) -> StatusLook {
    let now = clock.local();

    if upcoming_events
        .events
        .iter()
        .any(|event| event.phase(now) == EventPhase::Ongoing)
    {
        StatusLook::default()
    } else if upcoming_events.failed_subscription_names.is_empty() {
        StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        }
    } else {
        StatusLook {
            severity: Severity::Warning,
            ..StatusLook::default()
        }
    }
}

fn upcoming_events_section(
    upcoming_events: &UpcomingEventList,
    maximum_table_rows: NonZeroUsize,
    clock: Clock,
) -> SectionBody {
    let now = clock.local();
    let rows: Vec<_> = upcoming_events
        .events
        .iter()
        .filter(|event| event.phase(now) != EventPhase::Ended)
        .map(|event| EventRow {
            event,
            provider: &upcoming_events.provider,
        })
        .collect();
    let failed_note = upcoming_events.failed_subscription_names.iter().fold(
        String::new(),
        |mut note, calendar_name| {
            write!(note, " Calendar {calendar_name} could not be downloaded.").unwrap();
            note
        },
    );
    let caption = format!(
        "{}{failed_note}",
        calendar_count_caption(upcoming_events.calendar_count)
    );
    if rows.is_empty() {
        return SectionBody {
            caption: Caption::Captioned(caption),
            content: SectionContent::Paragraph("no upcoming events".into()),
        };
    }
    SectionBody {
        caption: Caption::Captioned(caption),
        content: SectionContent::WideTable(
            headed_grouped_table(
                [
                    ColumnHeading::titled("Date"),
                    ColumnHeading::titled("Time"),
                    ColumnHeading::titled("Location").align_x(Horizontal::Left),
                ],
                rows.chunk_by(|earlier, later| earlier.starts_on() == later.starts_on()),
            )
            .truncated_to(maximum_table_rows),
        ),
    }
}

fn calendar_app_section(calendar_app: &CalendarAppLink) -> SectionBody {
    match nextcloud_app_link(
        "open Calendar",
        &calendar_app.provider,
        NextcloudWebRoot::calendar_app,
    ) {
        Some(link) => SectionBody::from(dictionary_table([link])),
        None => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the CalDAV server has no web app to link".into()),
        },
    }
}

pub struct UpcomingEvents {
    pub events: LatestSourceValue<UpcomingEventListSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum UpcomingEventsMessage {
    Events(Box<Result<UpcomingEventList, <UpcomingEventListSource as Source>::SourceError>>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for UpcomingEventsMessage {
    fn from(message: NodeStateMessage) -> Self {
        UpcomingEventsMessage::State(message)
    }
}

impl UpcomingEvents {
    #[must_use]
    pub fn presence(&self, configured: Presence) -> Presence {
        match (NodeValue::from(&self.events), configured) {
            (NodeValue::Missing(_), Presence::Unlisted) => Presence::Unlisted,
            (NodeValue::Missing(cause), Presence::Listed) => cause.presence(),
            (NodeValue::Fresh(_) | NodeValue::Stale(_), _) => Presence::Listed,
        }
    }

    fn alert(events: &UpcomingEventList, clock: Clock) -> NodeAlert<UpcomingEventsMessage> {
        NodeAlert::from(upcoming_events_state(events, clock))
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        clock: Clock,
    ) -> Element<'node, UpcomingEventsMessage> {
        let look = match self.events.get() {
            Some(events) => upcoming_events_state(events, clock),
            None => StatusLook::default(),
        };
        let look = self.state.recovery.shown_look(look, clock);
        status_glyph(
            UPCOMING_EVENT_LIST_FALLBACK_GLYPH,
            look,
            config.theme.font.icon_size_px,
        )
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, UpcomingEventsMessage> {
        NodeValue::from(&self.events).view(config, |events| {
            panel_figures(
                &config.theme.font,
                upcoming_events_label(events, clock, config.calendar.locale),
            )
            .into()
        })
    }
}

impl PanelNode for UpcomingEvents {
    type Message = UpcomingEventsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, UpcomingEventsMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, clock))
                    .value(self.value_view(config, clock))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, clock))
                .value(self.value_view(config, clock))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, clock),
        }
    }

    fn update(
        &mut self,
        message: UpcomingEventsMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<UpcomingEventsMessage> {
        match message {
            UpcomingEventsMessage::Events(delivery) => {
                self.events.receive(*delivery, clock);
                match self.events.get() {
                    Some(found) => self.state.raised(
                        &UpcomingEvents::alert(found, clock),
                        &self.name(),
                        config,
                        clock,
                        parent_state,
                    ),
                    None => NodeAction::None,
                }
            }
            UpcomingEventsMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for UpcomingEvents {
    fn name(&self) -> NodeName {
        NodeName::fixed(UpcomingEventListSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([
            self.events.section(|events| {
                upcoming_events_section(events, config.hover_cards.maximum_table_rows, clock)
            }),
            self.events.titled_section("Calendar app", |events_value| {
                calendar_app_section(&CalendarAppLink::from(events_value))
            }),
        ])
    }
}
