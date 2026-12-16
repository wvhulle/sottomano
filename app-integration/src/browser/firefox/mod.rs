pub mod favicons;
pub mod page_reports;

use crate::split_app_title::SplitAppTitle;

pub const FIREFOX_APP_IDS: [&str; 2] = ["firefox", "org.mozilla.firefox"];

const FIREFOX_BRANDS: [&str; 4] = [
    "Mozilla Firefox Private Browsing",
    "Firefox Private Browsing",
    "Mozilla Firefox",
    "Firefox",
];

#[must_use]
pub fn split_firefox_title(title: &str) -> Option<SplitAppTitle> {
    SplitAppTitle::before_brand(title, &FIREFOX_BRANDS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::split_app_title::in_context;

    #[test]
    fn firefox_titles_split_into_page_and_site() {
        assert_eq!(
            split_firefox_title("Inbox — user@example.com — Mozilla Firefox"),
            Some(in_context("Inbox", "user@example.com"))
        );
        assert_eq!(split_firefox_title("about:blank"), None);
    }
}
