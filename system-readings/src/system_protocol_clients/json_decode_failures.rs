use std::{
    error,
    fmt::{self, Display, Formatter},
};

use serde_json::error::Category;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonDecodeFailure {
    pub category: Category,
    pub line: usize,
    pub column: usize,
}

impl From<serde_json::Error> for JsonDecodeFailure {
    fn from(decode_error: serde_json::Error) -> Self {
        Self {
            category: decode_error.classify(),
            line: decode_error.line(),
            column: decode_error.column(),
        }
    }
}

impl Display for JsonDecodeFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let category_description = match self.category {
            Category::Io => "input failed",
            Category::Syntax => "malformed JSON",
            Category::Data => "JSON of an unexpected shape",
            Category::Eof => "JSON ended early",
        };
        write!(
            formatter,
            "{category_description} at line {}, column {}",
            self.line, self.column
        )
    }
}

impl error::Error for JsonDecodeFailure {}
