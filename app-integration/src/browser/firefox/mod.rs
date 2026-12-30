pub mod developer_edition;
pub mod favicons;
pub mod firefox_tabs;
pub mod release;
pub mod tab_details;

use self::{
    developer_edition::{DEVELOPER_EDITION_APP_IDS, DEVELOPER_EDITION_TITLE_BRANDS},
    release::{RELEASE_APP_IDS, RELEASE_TITLE_BRANDS},
};

#[must_use]
pub fn is_firefox(app_id: &str) -> bool {
    RELEASE_APP_IDS.contains(&app_id) || DEVELOPER_EDITION_APP_IDS.contains(&app_id)
}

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
