use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter, Write},
    num::NonZeroUsize,
    ops::Index,
};

use chrono::{DateTime, Local, Locale, NaiveDate};
use corredo::popovers::ControlledValue;
use iced::{Element, alignment::Horizontal};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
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
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::{
        localized_durations::{relative_day_word, relative_moment_text},
        localized_time::LocalizedTimeFormat,
    },
    shell_theme::{
        engaged_looks::status_glyph,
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

use super::{CaldavGroup, CaldavInput};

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
    pub state: ChildState,
    pub sections: BTreeMap<UpcomingEventsSection, SectionNode<UpcomingEvents>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UpcomingEventsSection {
    Events,
    CalendarApp,
}

impl Default for UpcomingEvents {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    UpcomingEventsSection::Events,
                    SectionNode::<UpcomingEvents>::listed(
                        UpcomingEventListSource::NAME,
                        |_node, input, config, clock| {
                            input.events.section(|events| {
                                upcoming_events_section(
                                    events,
                                    config.hover_cards.maximum_table_rows,
                                    clock,
                                )
                            })
                        },
                    ),
                ),
                (
                    UpcomingEventsSection::CalendarApp,
                    SectionNode::<UpcomingEvents>::listed(
                        "Calendar app",
                        |_node, input, _config, _clock| {
                            input.events.section(|events| {
                                calendar_app_section(&CalendarAppLink::from(events))
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for UpcomingEvents {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(UpcomingEventListSource::NAME)
    }
}

impl Index<UpcomingEventsSection> for UpcomingEvents {
    type Output = SectionNode<UpcomingEvents>;

    fn index(&self, section: UpcomingEventsSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for UpcomingEvents {
    type ChildKey = UpcomingEventsSection;
    type Child = SectionNode<UpcomingEvents>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = CaldavInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = UpcomingEventsSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<CaldavGroup> for UpcomingEvents {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: CaldavInput<'_>, _clock: Clock) -> Presence {
        match NodeValue::from(input.events) {
            NodeValue::Missing(cause) => match input.configured {
                Presence::Unlisted => Presence::Unlisted,
                Presence::Listed => cause.presence(),
            },
            NodeValue::Fresh(_) | NodeValue::Stale(_) => Presence::Listed,
        }
    }

    fn icon<'node>(
        &'node self,
        input: CaldavInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Infallible> {
        let look = match input.events.get() {
            Some(events) => upcoming_events_state(events, clock),
            None => StatusLook::default(),
        };
        status_glyph(
            UPCOMING_EVENT_LIST_FALLBACK_GLYPH,
            self.state.indicator().recovery.shown_look(look, clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: CaldavInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        ControlledValue::Uncontrolled(NodeValue::from(input.events).view(config, |events| {
            panel_figures(
                &config.theme.font,
                upcoming_events_label(events, clock, config.calendar.locale),
            )
            .into()
        }))
    }

    fn reading_changed(
        &mut self,
        input: CaldavInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<Infallible>> {
        match input.events.get() {
            Some(found) => self.state.indicator_mut().observed(
                upcoming_events_state(found, clock).severity,
                config,
                clock,
            ),
            None => NodeAction::None,
        }
    }
}
