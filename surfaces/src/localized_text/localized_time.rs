use std::fmt::Display;

use chrono::{DateTime, Local, Locale, TimeZone};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LocalizedTimeFormat {
    TimeOfDay,
    HourOfDay,
    HourAndMinute,
    Date,
    DateAndTime,
    WeekdayDate,
    WeekdayDateAndMinute,
    Weekday,
    AbbreviatedWeekday,
    AbbreviatedWeekdayAndMinute,
}

impl LocalizedTimeFormat {
    pub fn format<Tz: TimeZone>(self, at: &DateTime<Tz>, locale: Locale) -> String
    where
        Tz::Offset: Display,
    {
        self.format_in_own_zone(&at.with_timezone(&Local), locale)
    }

    pub fn format_in_own_zone<Tz: TimeZone>(self, at: &DateTime<Tz>, locale: Locale) -> String
    where
        Tz::Offset: Display,
    {
        at.format_localized(self.specifier(at, locale), locale)
            .to_string()
    }

    fn specifier<Tz: TimeZone>(self, at: &DateTime<Tz>, locale: Locale) -> &'static str
    where
        Tz::Offset: Display,
    {
        match self {
            LocalizedTimeFormat::TimeOfDay => "%X",
            LocalizedTimeFormat::HourOfDay
                if clock_convention(at, locale) == ClockConvention::TwelveHour =>
            {
                "%-I %p"
            }
            LocalizedTimeFormat::HourOfDay => "%H",
            LocalizedTimeFormat::HourAndMinute
                if clock_convention(at, locale) == ClockConvention::TwelveHour =>
            {
                "%-I:%M %p"
            }
            LocalizedTimeFormat::HourAndMinute => "%H:%M",
            LocalizedTimeFormat::Date => "%x",
            LocalizedTimeFormat::DateAndTime => "%x %X",
            LocalizedTimeFormat::WeekdayDate => "%a %x",
            LocalizedTimeFormat::WeekdayDateAndMinute
                if clock_convention(at, locale) == ClockConvention::TwelveHour =>
            {
                "%a %x %-I:%M %p"
            }
            LocalizedTimeFormat::WeekdayDateAndMinute => "%a %x %H:%M",
            LocalizedTimeFormat::Weekday => "%A",
            LocalizedTimeFormat::AbbreviatedWeekday => "%a",
            LocalizedTimeFormat::AbbreviatedWeekdayAndMinute
                if clock_convention(at, locale) == ClockConvention::TwelveHour =>
            {
                "%a %-I:%M %p"
            }
            LocalizedTimeFormat::AbbreviatedWeekdayAndMinute => "%a %H:%M",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClockConvention {
    TwelveHour,
    TwentyFourHour,
}

fn clock_convention<Tz: TimeZone>(at: &DateTime<Tz>, locale: Locale) -> ClockConvention
where
    Tz::Offset: Display,
{
    if at.format_localized("%p", locale).to_string().is_empty() {
        ClockConvention::TwentyFourHour
    } else {
        ClockConvention::TwelveHour
    }
}
