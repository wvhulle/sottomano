use std::fmt;

use bytesize::ByteSize;
use serde::{Deserialize, Serialize};
use zbus::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct BrowserProcessId(pub i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct BrowserTabId(pub i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct BrowserWindowId(pub i32);

impl BrowserWindowId {
    pub const WINDOW_ID_NONE: Self = BrowserWindowId(-1);
}

impl Default for BrowserWindowId {
    fn default() -> Self {
        Self::WINDOW_ID_NONE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct BrowserDownloadId(pub u32);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct DownloadCount(pub u32);

impl fmt::Display for BrowserDownloadId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "kebab-case")]
#[zvariant(signature = "s")]
pub enum TabMuting {
    Mute,
    Unmute,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "kebab-case")]
#[zvariant(signature = "s")]
pub enum TabSound {
    #[default]
    Silent,
    Audible,
    Muted,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "kebab-case")]
#[zvariant(signature = "s")]
pub enum BrowsingPrivacy {
    #[default]
    Regular,
    Private,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "kebab-case")]
#[zvariant(signature = "s")]
pub enum PageLoad {
    #[default]
    Loaded,
    Loading,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ReportedCaptures {
    pub camera: bool,
    pub microphone: bool,
    pub screen: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[zvariant(signature = "(utt)")]
pub struct ReportedDownloads {
    pub active: DownloadCount,
    pub received: ByteSize,
    pub total: ByteSize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct OpenBrowserPage {
    pub tab_id: BrowserTabId,
    #[serde(default)]
    pub window_id: BrowserWindowId,
    pub window_title: String,
    pub host: String,
    #[serde(default)]
    pub url: String,
    pub favicon_url: String,
    pub sound: TabSound,
    pub container_name: String,
    pub privacy: BrowsingPrivacy,
    #[serde(default)]
    pub captures: ReportedCaptures,
    #[serde(default)]
    pub load: PageLoad,
    #[serde(default)]
    pub downloads: ReportedDownloads,
}

pub const BROWSER_HOST_BINARY: &str = "sottomano-browser-host";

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
        download_id: BrowserDownloadId,
        file_name: String,
        stage: DownloadStage,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum HostFrame {
    SetTabMuted {
        tab_id: BrowserTabId,
        muting: TabMuting,
    },
}

#[zbus::proxy(
    interface = "work.sottomano.BrowserPageReports1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/BrowserPageReports"
)]
pub trait BrowserPageReports {
    fn report_open_pages(&self, pages: &[OpenBrowserPage]) -> zbus::Result<()>;

    #[zbus(signal)]
    fn tab_mute_requested(
        &self,
        browser_pid: BrowserProcessId,
        tab_id: BrowserTabId,
        muting: TabMuting,
    ) -> zbus::Result<()>;
}
