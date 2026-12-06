use std::num::NonZeroUsize;

use chrono::{DateTime, Local, Locale, NaiveDate};
use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{
            LineOverflow, Section, SectionTitle, SectionWidget, dictionary_table,
            headed_grouped_table,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{
        localized_durations::{relative_day_word, relative_moment_text},
        localized_time::LocalizedTimeFormat,
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource,
    caldav_tasks_events::{
        agenda_moment_zones::AgendaMoment,
        caldav_event_query::{EventPhase, UpcomingEvent},
        caldav_server_provider::CaldavProvider,
        caldav_upcoming_events::UpcomingEventList,
        nextcloud_web_links::NextcloudWebRoot,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{CaldavGroup, CaldavMessage};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_node::{Absence, Held, Indicator, PanelNode, Presence},
};

const LISTED_EVENTS: NonZeroUsize = NonZeroUsize::new(10).unwrap();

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

pub(crate) const UPCOMING_EVENT_LIST_FALLBACK_GLYPH: IconGlyph =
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

pub(crate) fn upcoming_events_hover_card(
    upcoming_events: &UpcomingEventList,
    clock: Clock,
) -> Vec<Section> {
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
    let failed_subscription_sections =
        upcoming_events
            .failed_subscription_names
            .iter()
            .map(|calendar_name| {
                Section::new(
                    "Error",
                    SectionWidget::paragraph(format!(
                        "calendar {calendar_name} could not be downloaded"
                    )),
                )
            });
    failed_subscription_sections
        .chain([
            Section::new(
                SectionTitle::captioned(
                    "Agenda",
                    calendar_count_caption(upcoming_events.calendar_count),
                ),
                headed_grouped_table(
                    [
                        ColumnHeading::titled("Date"),
                        ColumnHeading::titled("Time"),
                        ColumnHeading::titled("Location").align_x(Horizontal::Left),
                    ],
                    rows.chunk_by(|earlier, later| earlier.starts_on() == later.starts_on()),
                )
                .truncated_to(LISTED_EVENTS),
            )
            .line_overflow(LineOverflow::ScrollSideways),
            Section::new(
                "Links",
                dictionary_table(nextcloud_app_link(
                    "open Calendar",
                    &upcoming_events.provider,
                    NextcloudWebRoot::calendar_app,
                )),
            ),
        ])
        .collect()
}

pub struct UpcomingEvents<'model> {
    pub caldav: &'model CaldavGroup,
    pub configured: Presence,
}

impl<'model> PanelNode<'model> for UpcomingEvents<'model> {
    type Message = CaldavMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(UpcomingEventList::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(UPCOMING_EVENT_LIST_FALLBACK_GLYPH)
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.caldav
            .upcoming_events
            .sections_described_by(|snapshot| upcoming_events_hover_card(snapshot, clock))
    }
}

impl<'model> Indicator<'model> for UpcomingEvents<'model> {
    type Reading = UpcomingEventList;

    fn reading(&self) -> Held<'model, UpcomingEventList> {
        match (Held::from(&self.caldav.upcoming_events), self.configured) {
            (Held::Absent(absence), Presence::Unlisted) => Held::Absent(Absence {
                presence: Presence::Unlisted,
                ..absence
            }),
            (held, _) => held,
        }
    }

    fn readout(
        &self,
        upcoming_events: &'model UpcomingEventList,
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(upcoming_events_label(
                upcoming_events,
                clock,
                config.calendar.locale,
            )),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        upcoming_events: &'model UpcomingEventList,
        _config: &'model Config,
        clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            UpcomingEventList::NAME,
            upcoming_events_state(upcoming_events, clock),
        )
    }
}
