use std::str::FromStr;

use calcard::{
    common::{DateTimeResult, timezone::Tz as CalendarZone},
    icalendar::ICalendarEntry,
};
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use chrono_tz::Tz;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgendaMoment {
    AllDay(NaiveDate),
    Floating(NaiveDateTime),
    Zoned(DateTime<Tz>),
}

impl AgendaMoment {
    #[must_use]
    pub fn default_event_end(self) -> Self {
        match self {
            AgendaMoment::AllDay(day) => day.succ_opt().map_or(self, AgendaMoment::AllDay),
            AgendaMoment::Floating(_) | AgendaMoment::Zoned(_) => self,
        }
    }

    #[must_use]
    pub fn starts_in<Z: TimeZone>(self, viewer: &Z) -> DateTime<Z> {
        match self {
            AgendaMoment::AllDay(day) => wall_clock_in(viewer, day.and_time(NaiveTime::MIN)),
            AgendaMoment::Floating(wall_clock) => wall_clock_in(viewer, wall_clock),
            AgendaMoment::Zoned(instant) => instant.with_timezone(viewer),
        }
    }

    #[must_use]
    pub fn starts_at(self) -> DateTime<Local> {
        self.starts_in(&Local)
    }

    #[must_use]
    pub fn day_in<Z: TimeZone>(self, viewer: &Z) -> NaiveDate {
        match self {
            AgendaMoment::AllDay(day) => day,
            AgendaMoment::Floating(_) | AgendaMoment::Zoned(_) => {
                self.starts_in(viewer).date_naive()
            }
        }
    }

    #[must_use]
    pub fn passage_at(self, now: DateTime<Local>) -> DeadlinePassage {
        let passed = match self {
            AgendaMoment::AllDay(day) => day < now.date_naive(),
            AgendaMoment::Floating(_) | AgendaMoment::Zoned(_) => self.starts_at() < now,
        };
        if passed {
            DeadlinePassage::Passed
        } else {
            DeadlinePassage::Ahead
        }
    }

    #[must_use]
    pub fn source_zone(self) -> Option<Tz> {
        match self {
            AgendaMoment::Zoned(instant) => Some(instant.timezone()),
            AgendaMoment::AllDay(_) | AgendaMoment::Floating(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UnreadableCalendarMoment {
    #[error("value is not a date or date-time")]
    NotDateTime,
    #[error("date-time is out of range")]
    OutOfRange,
    #[error("UTC offset does not map to a single instant")]
    AmbiguousOffset,
}

impl TryFrom<&ICalendarEntry> for AgendaMoment {
    type Error = UnreadableCalendarMoment;

    fn try_from(entry: &ICalendarEntry) -> Result<Self, Self::Error> {
        let written_moment = entry
            .values
            .first()
            .and_then(|value| value.as_partial_date_time())
            .ok_or(UnreadableCalendarMoment::NotDateTime)?;
        let DateTimeResult { date_time, offset } = written_moment
            .to_date_time()
            .ok_or(UnreadableCalendarMoment::OutOfRange)?;
        if !written_moment.has_time() {
            return Ok(AgendaMoment::AllDay(date_time.date()));
        }
        if let Some(utc_offset) = offset {
            let instant = utc_offset
                .from_local_datetime(&date_time)
                .single()
                .ok_or(UnreadableCalendarMoment::AmbiguousOffset)?;
            return Ok(AgendaMoment::Zoned(instant.with_timezone(&Tz::UTC)));
        }
        let Some(zone) = entry.tz_id().and_then(resolved_zone) else {
            return Ok(AgendaMoment::Floating(date_time));
        };
        let Some(instant) = zone.from_local_datetime(&date_time).earliest() else {
            return Ok(AgendaMoment::Floating(date_time));
        };
        Ok(AgendaMoment::Zoned(instant))
    }
}

impl From<DateTime<CalendarZone>> for AgendaMoment {
    fn from(instant: DateTime<CalendarZone>) -> Self {
        match instant.timezone() {
            CalendarZone::Floating => AgendaMoment::Floating(instant.naive_local()),
            CalendarZone::Fixed(_) => AgendaMoment::Zoned(instant.with_timezone(&Tz::UTC)),
            CalendarZone::Tz(zone) => AgendaMoment::Zoned(instant.with_timezone(&zone)),
        }
    }
}

fn resolved_zone(tzid: &str) -> Option<Tz> {
    match CalendarZone::from_str(tzid) {
        Ok(CalendarZone::Tz(zone)) => Some(zone),
        Ok(CalendarZone::Floating | CalendarZone::Fixed(_)) | Err(()) => None,
    }
}

fn wall_clock_in<Z: TimeZone>(viewer: &Z, wall_clock: NaiveDateTime) -> DateTime<Z> {
    viewer
        .from_local_datetime(&wall_clock)
        .earliest()
        .unwrap_or_else(|| viewer.from_utc_datetime(&wall_clock))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeadlinePassage {
    Passed,
    Ahead,
}

#[cfg(test)]
mod tests {
    use calcard::icalendar::{ICalendar, ICalendarProperty};
    use chrono::{TimeZone, Utc};

    use super::*;

    fn written_start(dtstart_line: &str) -> AgendaMoment {
        let calendar = ICalendar::parse(format!(
            "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:fixture\r\n{dtstart_line}\r\nEND:VEVENT\r\\
             nEND:VCALENDAR\r\n"
        ))
        .unwrap();
        calendar
            .components
            .iter()
            .find_map(|component| component.property(&ICalendarProperty::Dtstart))
            .map(|entry| AgendaMoment::try_from(entry).unwrap())
            .unwrap()
    }

    #[test]
    fn a_windows_zone_name_resolves_to_its_iana_zone() {
        let moment = written_start("DTSTART;TZID=W. Europe Standard Time:20261030T140000");
        assert_eq!(
            moment.starts_in(&Utc),
            Utc.with_ymd_and_hms(2026, 10, 30, 13, 0, 0).unwrap()
        );
    }
}
