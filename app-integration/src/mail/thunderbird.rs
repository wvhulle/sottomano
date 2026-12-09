use crate::split_app_title::SplitAppTitle;

pub const THUNDERBIRD_APP_IDS: [&str; 3] = [
    "thunderbird",
    "org.mozilla.Thunderbird",
    "net.thunderbird.Thunderbird",
];

const THUNDERBIRD_BRANDS: [&str; 2] = ["Mozilla Thunderbird", "Thunderbird"];

#[must_use]
pub fn split_thunderbird_title(title: &str) -> Option<SplitAppTitle> {
    SplitAppTitle::before_brand(title, &THUNDERBIRD_BRANDS)
}
