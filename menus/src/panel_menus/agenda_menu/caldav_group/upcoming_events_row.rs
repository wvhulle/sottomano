use std::num::NonZeroUsize;

use chrono::{DateTime, Local, Locale, NaiveDate};
use iced::{Element, Subscription, alignment::Horizontal};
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
            headed_grouped_table, hover_card_source_delivery::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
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
use sottomano_toml_config::{
    panel_menus::agenda_menu::caldav_account::CaldavAccountConfig, severity::Severity,
};

use super::CaldavGroup;
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{agenda_menu::caldav_group::CaldavGroupNode, menu_routing::PanelMenusMessage},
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

pub(crate) fn upcoming_events_indicator(
    upcoming_events: &UpcomingEventList,
    clock: Clock,
    locale: Locale,
) -> GroupIndicator<'_> {
    let now = clock.local();
    let label = match upcoming_events.next_event(now) {
        Some(event) => starts_label(event.start, now, locale),
        None => empty_agenda_label(&upcoming_events.failed_subscription_names),
    };
    let state = if upcoming_events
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
    };
    GroupIndicator::glyph_only(UpcomingEventList::NAME, UPCOMING_EVENT_LIST_FALLBACK_GLYPH)
        .with_status_look(state)
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(label),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |card_clock| {
            upcoming_events_hover_card(upcoming_events, card_clock)
        }))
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

impl CaldavGroup {
    pub(super) fn upcoming_events_rows(
        &self,
        config: &CaldavAccountConfig,
        clock: Clock,
        locale: Locale,
    ) -> Vec<GroupIndicator<'_>> {
        if self.upcoming_events.awaits_first_delivery() && self.account(config).is_none() {
            return Vec::new();
        }
        self.upcoming_events
            .indicator_rows(
                |held_snapshot| {
                    upcoming_events_indicator(held_snapshot, clock, locale).when_shown()
                },
                UPCOMING_EVENT_LIST_FALLBACK_GLYPH,
            )
            .into_iter()
            .map(|events_row| self.wired_upcoming_events_indicator(events_row))
            .collect()
    }

    fn wired_upcoming_events_indicator<'view>(
        &'view self,
        events_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        events_indicator.with_hover_card(Box::new(move |card_clock| {
            self.upcoming_events
                .sections_described_by(|snapshot| upcoming_events_hover_card(snapshot, card_clock))
        }))
    }
}

pub struct UpcomingEventsRow<'model> {
    pub group: CaldavGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for UpcomingEventsRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
