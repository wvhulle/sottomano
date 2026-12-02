use std::env;

use chrono::Locale;
use chrono_tz::{Asia, Tz};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct CalendarChoice {
    pub locale: Option<String>,
    pub other_time_zones: Vec<Tz>,
}

impl Default for CalendarChoice {
    fn default() -> Self {
        Self {
            locale: None,
            other_time_zones: vec![Asia::Shanghai],
        }
    }
}

#[derive(Debug, Clone)]
pub struct Calendar {
    pub locale: Locale,
    pub other_time_zones: Vec<Tz>,
}

#[must_use]
pub fn environment_locale_name(variables: &[&str]) -> Option<String> {
    variables
        .iter()
        .filter_map(|variable| match env::var(variable) {
            Ok(value) => Some(value),
            Err(env::VarError::NotPresent) => None,
            Err(env::VarError::NotUnicode(raw_value)) => {
                tracing::warn!("locale: {variable} is not unicode: {raw_value:?}");
                None
            }
        })
        .find(|value| !value.is_empty())
        .map(|locale_name| without_codeset(&locale_name))
}

#[must_use]
pub fn locale_from_environment() -> Locale {
    let Some(locale_name) = environment_locale_name(&["LC_ALL", "LC_TIME", "LANG"]) else {
        return Locale::default();
    };
    match locale_name.as_str() {
        "C" | "POSIX" => Locale::default(),
        language_tag => language_tag.parse().unwrap_or_else(|unknown_locale| {
            tracing::warn!("calendar: locale {locale_name} is not supported: {unknown_locale:?}");
            Locale::default()
        }),
    }
}

fn without_codeset(locale: &str) -> String {
    let modifier = locale.find('@').map_or("", |at| &locale[at..]);
    let name = locale.find(['.', '@']).map_or(locale, |end| &locale[..end]);
    format!("{name}{modifier}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codeset_is_dropped_and_modifier_kept() {
        assert_eq!(without_codeset("en_US.UTF-8"), "en_US");
        assert_eq!(without_codeset("aa_ER.UTF-8@saaho"), "aa_ER@saaho");
        assert_eq!(without_codeset("nl_BE"), "nl_BE");
    }

    #[test]
    fn stripped_names_parse_as_locales() {
        assert_eq!(
            without_codeset("nl_BE.UTF-8").parse::<Locale>().ok(),
            Some(Locale::nl_BE)
        );
    }
}
