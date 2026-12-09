use crate::split_app_title::SplitAppTitle;

pub const VISUAL_STUDIO_CODE_APP_IDS: [&str; 4] = [
    "code",
    "code-url-handler",
    "codium",
    "com.visualstudio.code",
];

const VISUAL_STUDIO_CODE_BRANDS: [&str; 2] = ["Visual Studio Code", "VSCodium"];

#[must_use]
pub fn split_visual_studio_code_title(title: &str) -> Option<SplitAppTitle> {
    SplitAppTitle::before_brand(title, &VISUAL_STUDIO_CODE_BRANDS)
}
