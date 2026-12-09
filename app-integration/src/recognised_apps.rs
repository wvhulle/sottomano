use crate::{
    browser::{
        branded_browsers::BrandedBrowser,
        firefox::{FIREFOX_APP_IDS, split_firefox_title},
    },
    editor::{
        visual_studio_code::{VISUAL_STUDIO_CODE_APP_IDS, split_visual_studio_code_title},
        zed::{ZED_APP_IDS, split_zed_title},
    },
    mail::thunderbird::{THUNDERBIRD_APP_IDS, split_thunderbird_title},
    split_app_title::SplitAppTitle,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecognisedApp {
    Firefox,
    BrandedBrowser(BrandedBrowser),
    VisualStudioCode,
    Zed,
    Thunderbird,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecognisedAppKind {
    Browser,
    Editor,
    Mail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnrecognisedApp;

impl TryFrom<&str> for RecognisedApp {
    type Error = UnrecognisedApp;

    fn try_from(app_id: &str) -> Result<Self, Self::Error> {
        if FIREFOX_APP_IDS.contains(&app_id) {
            return Ok(RecognisedApp::Firefox);
        }
        if VISUAL_STUDIO_CODE_APP_IDS.contains(&app_id) {
            return Ok(RecognisedApp::VisualStudioCode);
        }
        if ZED_APP_IDS.contains(&app_id) {
            return Ok(RecognisedApp::Zed);
        }
        if THUNDERBIRD_APP_IDS.contains(&app_id) {
            return Ok(RecognisedApp::Thunderbird);
        }
        BrandedBrowser::recognised_app_id(app_id)
            .map(RecognisedApp::BrandedBrowser)
            .ok_or(UnrecognisedApp)
    }
}

impl RecognisedApp {
    #[must_use]
    pub fn kind(self) -> RecognisedAppKind {
        match self {
            RecognisedApp::Firefox | RecognisedApp::BrandedBrowser(_) => RecognisedAppKind::Browser,
            RecognisedApp::VisualStudioCode | RecognisedApp::Zed => RecognisedAppKind::Editor,
            RecognisedApp::Thunderbird => RecognisedAppKind::Mail,
        }
    }

    #[must_use]
    pub fn split_title(self, title: &str) -> Option<SplitAppTitle> {
        match self {
            RecognisedApp::Firefox => split_firefox_title(title),
            RecognisedApp::BrandedBrowser(browser) => browser.split_title(title),
            RecognisedApp::VisualStudioCode => split_visual_studio_code_title(title),
            RecognisedApp::Zed => split_zed_title(title),
            RecognisedApp::Thunderbird => split_thunderbird_title(title),
        }
    }
}
