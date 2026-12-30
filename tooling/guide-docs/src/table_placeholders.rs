use std::collections::BTreeMap;

const PLACEHOLDER_OPENING: &str = "<!-- ";
const PLACEHOLDER_CLOSING: &str = " -->";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TablePlaceholderError {
    #[error("the placeholder `{0}` appears more than once")]
    Repeated(String),
    #[error("the placeholder `{0}` names nothing the shell shows")]
    Unknown(String),
    #[error("there is no placeholder `{0}`; add `<!-- {0} -->`")]
    Missing(String),
}

pub fn placeholder_name(line: &str) -> Option<&str> {
    line.strip_prefix(PLACEHOLDER_OPENING)?
        .strip_suffix(PLACEHOLDER_CLOSING)
}

pub fn with_filled_tables(
    markdown: &str,
    tables: &BTreeMap<String, String>,
) -> Result<String, TablePlaceholderError> {
    let mut unplaced_tables = tables.clone();
    let mut filled = String::new();
    for line in markdown.lines() {
        match placeholder_name(line) {
            Some(table_name) => match unplaced_tables.remove(table_name) {
                Some(table) => filled.push_str(&table),
                None if tables.contains_key(table_name) => {
                    return Err(TablePlaceholderError::Repeated(table_name.to_owned()));
                }
                None => return Err(TablePlaceholderError::Unknown(table_name.to_owned())),
            },
            None => filled.push_str(line),
        }
        filled.push('\n');
    }
    match unplaced_tables.into_keys().next() {
        Some(table_name) => Err(TablePlaceholderError::Missing(table_name)),
        None => Ok(filled),
    }
}

#[cfg(test)]
mod table_placeholder_tests {
    use std::collections::BTreeMap;

    use super::{TablePlaceholderError, with_filled_tables};

    fn lock_tables() -> BTreeMap<String, String> {
        BTreeMap::from([("indicators:Lock".to_owned(), "| Lock |".to_owned())])
    }

    #[test]
    fn a_table_replaces_its_placeholder() {
        assert_eq!(
            with_filled_tables("## Lock\n\n<!-- indicators:Lock -->\n", &lock_tables()),
            Ok("## Lock\n\n| Lock |\n".to_owned())
        );
    }

    #[test]
    fn missing_repeated_and_unknown_placeholders_are_refused() {
        assert_eq!(
            with_filled_tables("## Lock\n", &lock_tables()),
            Err(TablePlaceholderError::Missing("indicators:Lock".to_owned()))
        );
        assert_eq!(
            with_filled_tables(
                "<!-- indicators:Lock -->\n<!-- indicators:Lock -->\n",
                &lock_tables()
            ),
            Err(TablePlaceholderError::Repeated(
                "indicators:Lock".to_owned()
            ))
        );
        assert_eq!(
            with_filled_tables("<!-- indicators:Sleep -->\n", &lock_tables()),
            Err(TablePlaceholderError::Unknown(
                "indicators:Sleep".to_owned()
            ))
        );
    }
}
