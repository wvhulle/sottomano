use std::collections::BTreeMap;

const START_SUFFIX: &str = ":start -->";
const MARKER_PREFIX: &str = "<!-- ";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum MarkedSectionError {
    #[error("the section `{0}` is not closed")]
    Unclosed(String),
    #[error("the section `{0}` appears more than once")]
    Repeated(String),
    #[error("the section `{0}` names nothing the shell shows")]
    Unknown(String),
    #[error("there is no section `{0}`; add `<!-- {0}:start -->` and `<!-- {0}:end -->`")]
    Missing(String),
}

fn started_section(line: &str) -> Option<&str> {
    line.strip_prefix(MARKER_PREFIX)?.strip_suffix(START_SUFFIX)
}

pub fn filled_sections(
    markdown: &str,
    mut section_bodies: BTreeMap<String, String>,
) -> Result<String, MarkedSectionError> {
    let known_names: Vec<String> = section_bodies.keys().cloned().collect();
    let mut filled = String::new();
    let mut lines = markdown.lines();
    while let Some(line) = lines.next() {
        filled.push_str(line);
        filled.push('\n');
        let Some(section_name) = started_section(line) else {
            continue;
        };
        let Some(body) = section_bodies.remove(section_name) else {
            let section_name = section_name.to_owned();
            return Err(if known_names.contains(&section_name) {
                MarkedSectionError::Repeated(section_name)
            } else {
                MarkedSectionError::Unknown(section_name)
            });
        };
        let end_marker = format!("{MARKER_PREFIX}{section_name}:end -->");
        if !lines.any(|skipped| skipped == end_marker) {
            return Err(MarkedSectionError::Unclosed(section_name.to_owned()));
        }
        filled.extend(["\n", &body, "\n\n", &end_marker, "\n"]);
    }
    match section_bodies.into_keys().next() {
        Some(section_name) => Err(MarkedSectionError::Missing(section_name)),
        None => Ok(filled),
    }
}
