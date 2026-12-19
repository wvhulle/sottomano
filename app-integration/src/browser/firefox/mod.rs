pub mod developer_edition;
pub mod favicons;
pub mod firefox_window;
pub mod page_details;
pub mod page_reports;
pub mod release;

use self::{
    developer_edition::{DEVELOPER_EDITION_APP_IDS, DEVELOPER_EDITION_TITLE_BRANDS},
    release::{RELEASE_APP_IDS, RELEASE_TITLE_BRANDS},
};

#[must_use]
pub fn firefox_title_brands(app_id: &str) -> Option<&'static [&'static str]> {
    if RELEASE_APP_IDS.contains(&app_id) {
        return Some(&RELEASE_TITLE_BRANDS);
    }
    if DEVELOPER_EDITION_APP_IDS.contains(&app_id) {
        return Some(&DEVELOPER_EDITION_TITLE_BRANDS);
    }
    None
}
