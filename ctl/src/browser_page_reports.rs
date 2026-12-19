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
pub enum TabCommand {
    Mute,
    Unmute,
    Reload,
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

pub const BROWSER_HOST_BINARY: &str = "sottomano-browser-host";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DownloadStage {
    Started,
    Finished,
    Failed { failure_reason: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ExtensionFrame {
    OpenPages {
        pages: serde_json::Value,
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
    TabCommand {
        tab_id: BrowserTabId,
        command: TabCommand,
    },
}

#[zbus::proxy(
    interface = "work.sottomano.BrowserPageReports1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/BrowserPageReports"
)]
pub trait BrowserPageReports {
    fn report_open_tabs(&self, tabs_json: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    fn tab_command_requested(
        &self,
        browser_pid: BrowserProcessId,
        tab_id: BrowserTabId,
        command: TabCommand,
    ) -> zbus::Result<()>;
}
