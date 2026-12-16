pub const RELEASE_APP_IDS: [&str; 2] = ["firefox", "org.mozilla.firefox"];

pub const RELEASE_TITLE_BRANDS: [&str; 4] = [
    "Mozilla Firefox Private Browsing",
    "Firefox Private Browsing",
    "Mozilla Firefox",
    "Firefox",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::split_app_title::title_without_brand;

    #[test]
    fn release_title_keeps_every_part_before_the_brand() {
        assert_eq!(
            title_without_brand(
                "Inbox — user@example.com — Mozilla Firefox",
                &RELEASE_TITLE_BRANDS
            ),
            Some("Inbox — user@example.com")
        );
    }

    #[test]
    fn release_private_title_strips_its_brand() {
        assert_eq!(
            title_without_brand(
                "Issues — Mozilla Firefox Private Browsing",
                &RELEASE_TITLE_BRANDS
            ),
            Some("Issues")
        );
    }

    #[test]
    fn developer_edition_title_keeps_its_brand_under_release_brands() {
        assert_eq!(
            title_without_brand("Issues — Firefox Developer Edition", &RELEASE_TITLE_BRANDS),
            None
        );
    }
}
