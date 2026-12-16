pub mod favicons;
pub mod page_reports;

use crate::split_app_title::title_without_brand;

pub const FIREFOX_APP_IDS: [&str; 3] = ["firefox", "org.mozilla.firefox", "firefox-devedition"];

const FIREFOX_BRANDS: [&str; 6] = [
    "Firefox Developer Edition Private Browsing",
    "Firefox Developer Edition",
    "Mozilla Firefox Private Browsing",
    "Firefox Private Browsing",
    "Mozilla Firefox",
    "Firefox",
];

#[must_use]
pub fn firefox_page_title(title: &str) -> &str {
    title_without_brand(title, &FIREFOX_BRANDS).unwrap_or(title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firefox_page_title_keeps_every_part_before_the_brand() {
        assert_eq!(
            firefox_page_title("Inbox — user@example.com — Mozilla Firefox"),
            "Inbox — user@example.com"
        );
        assert_eq!(
            firefox_page_title("Issues — Firefox Developer Edition"),
            "Issues"
        );
        assert_eq!(firefox_page_title("about:blank"), "about:blank");
    }
}
