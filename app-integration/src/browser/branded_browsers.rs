use crate::split_app_title::SplitAppTitle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrandedBrowser {
    LibreWolf,
    Chromium,
    GoogleChrome,
    Brave,
}

impl BrandedBrowser {
    #[must_use]
    pub fn recognised_app_id(app_id: &str) -> Option<Self> {
        match app_id {
            "librewolf" | "io.gitlab.librewolf-community" => Some(BrandedBrowser::LibreWolf),
            "chromium" | "chromium-browser" | "org.chromium.Chromium" => {
                Some(BrandedBrowser::Chromium)
            }
            "google-chrome" | "com.google.Chrome" => Some(BrandedBrowser::GoogleChrome),
            "brave-browser" | "com.brave.Browser" => Some(BrandedBrowser::Brave),
            _ => None,
        }
    }

    fn title_brand(self) -> &'static str {
        match self {
            BrandedBrowser::LibreWolf => "LibreWolf",
            BrandedBrowser::Chromium => "Chromium",
            BrandedBrowser::GoogleChrome => "Google Chrome",
            BrandedBrowser::Brave => "Brave",
        }
    }

    #[must_use]
    pub fn split_title(self, title: &str) -> Option<SplitAppTitle> {
        SplitAppTitle::before_brand(title, &[self.title_brand()])
    }
}
