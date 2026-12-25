use std::time::Duration;

use jiff::{
    Span, SpanRelativeTo,
    fmt::friendly::{Designator, SpanParser, SpanPrinter},
};
use serde::{Deserialize, Deserializer, Serializer, de::Error as DeserializeError};

const SECONDS_PER_DAY: u64 = 24 * 60 * 60;
static FRIENDLY_SPAN_PARSER: SpanParser = SpanParser::new();
static COMPACT_SPAN_PRINTER: SpanPrinter = SpanPrinter::new().designator(Designator::Compact);

pub fn parsed_friendly_duration(written_length: &str) -> Result<Duration, jiff::Error> {
    let written_span: Span = FRIENDLY_SPAN_PARSER.parse_span(written_length)?;
    Duration::try_from(written_span.to_duration(SpanRelativeTo::days_are_24_hours())?)
}

#[must_use]
pub fn friendly_duration_text(length: Duration) -> String {
    let whole_seconds = length.as_secs();
    if whole_seconds > 0
        && whole_seconds.is_multiple_of(SECONDS_PER_DAY)
        && length.subsec_nanos() == 0
    {
        return format!("{}d", whole_seconds / SECONDS_PER_DAY);
    }
    COMPACT_SPAN_PRINTER.unsigned_duration_to_string(&length)
}

pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Duration, D::Error> {
    parsed_friendly_duration(&String::deserialize(deserializer)?).map_err(D::Error::custom)
}

pub fn serialize<S: Serializer>(length: &Duration, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&friendly_duration_text(*length))
}
