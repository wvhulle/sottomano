pub const DEVELOPER_EDITION_APP_IDS: [&str; 1] = ["firefox-devedition"];

pub const DEVELOPER_EDITION_TITLE_BRANDS: [&str; 2] = [
    "Firefox Developer Edition Private Browsing",
    "Firefox Developer Edition",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::split_app_title::title_without_brand;

    #[test]
    fn developer_edition_title_strips_its_brand() {
        assert_eq!(
            title_without_brand(
                "Issues — Firefox Developer Edition",
                &DEVELOPER_EDITION_TITLE_BRANDS
            ),
            Some("Issues")
        );
    }

    #[test]
    fn developer_edition_private_title_strips_its_brand() {
        assert_eq!(
            title_without_brand(
                "Issues — Firefox Developer Edition Private Browsing",
                &DEVELOPER_EDITION_TITLE_BRANDS
            ),
            Some("Issues")
        );
    }

    #[test]
    fn release_title_keeps_its_brand_under_developer_edition_brands() {
        assert_eq!(
            title_without_brand("Issues — Mozilla Firefox", &DEVELOPER_EDITION_TITLE_BRANDS),
            None
        );
    }
}
