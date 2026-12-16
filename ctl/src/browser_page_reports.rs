use serde::{Deserialize, Serialize};
use zbus::Type;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct OpenBrowserPage {
    pub tab_id: i32,
    pub window_title: String,
    pub host: String,
    pub favicon_url: String,
    pub audible: bool,
    pub muted: bool,
    pub container_name: String,
    pub private: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DownloadStage {
    Started,
    Finished,
    Failed { failure_reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ExtensionFrame {
    OpenPages {
        pages: Vec<OpenBrowserPage>,
    },
    Download {
        download_id: u32,
        file_name: String,
        stage: DownloadStage,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum HostFrame {
    SetTabMuted { tab_id: i32, muted: bool },
}

#[zbus::proxy(
    interface = "work.sottomano.BrowserPageReports1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/BrowserPageReports"
)]
pub trait BrowserPageReports {
    fn report_open_pages(&self, pages: &[OpenBrowserPage]) -> zbus::Result<()>;

    #[zbus(signal)]
    fn tab_mute_requested(&self, browser_pid: i32, tab_id: i32, muted: bool) -> zbus::Result<()>;
}
