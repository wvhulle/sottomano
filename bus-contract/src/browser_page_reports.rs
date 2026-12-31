use std::{fmt, path::PathBuf};

use bytesize::ByteSize;
use serde::{Deserialize, Serialize};
use sottomano_system_ids::ProcessId;
use zbus::Type;

use crate::bus_contract::ControlCallRefusal;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct BrowserTabId(i32);

impl From<i32> for BrowserTabId {
    fn from(extension_number: i32) -> Self {
        BrowserTabId(extension_number)
    }
}

impl From<BrowserTabId> for i32 {
    fn from(extension_id: BrowserTabId) -> Self {
        extension_id.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct BrowserWindowId(i32);

impl From<i32> for BrowserWindowId {
    fn from(extension_number: i32) -> Self {
        BrowserWindowId(extension_number)
    }
}

impl From<BrowserWindowId> for i32 {
    fn from(extension_id: BrowserWindowId) -> Self {
        extension_id.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct BrowserDownloadId(u32);

impl From<u32> for BrowserDownloadId {
    fn from(extension_number: u32) -> Self {
        BrowserDownloadId(extension_number)
    }
}

impl From<BrowserDownloadId> for u32 {
    fn from(extension_id: BrowserDownloadId) -> Self {
        extension_id.0
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct DownloadCount(u32);

impl From<u32> for DownloadCount {
    fn from(extension_number: u32) -> Self {
        DownloadCount(extension_number)
    }
}

impl From<DownloadCount> for u32 {
    fn from(extension_id: DownloadCount) -> Self {
        extension_id.0
    }
}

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "kebab-case")]
#[zvariant(signature = "s")]
pub enum NewTabPlacement {
    #[default]
    SameWindow,
    OwnWindow,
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
    Running { received: ByteSize, total: ByteSize },
    Finished,
    Cancelled,
    Failed { failure_reason: String },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "kebab-case")]
pub enum DownloadOrigin {
    Window {
        window_id: BrowserWindowId,
    },
    #[default]
    Unreported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "origin", rename_all = "kebab-case")]
pub enum NewWindowContext {
    Plain,
    LikeTab { tab_id: BrowserTabId },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "content", rename_all = "kebab-case")]
pub enum NewWindowPage {
    Blank,
    Address { url: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DownloadCommand {
    Cancel,
    Retry,
    ShowInFolder,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "PathBuf", into = "PathBuf")]
pub enum DownloadedFile {
    Saved(PathBuf),
    #[default]
    Unlocated,
}

impl From<PathBuf> for DownloadedFile {
    fn from(file_path: PathBuf) -> Self {
        if file_path.as_os_str().is_empty() {
            DownloadedFile::Unlocated
        } else {
            DownloadedFile::Saved(file_path)
        }
    }
}

impl From<DownloadedFile> for PathBuf {
    fn from(file: DownloadedFile) -> Self {
        match file {
            DownloadedFile::Saved(file_path) => file_path,
            DownloadedFile::Unlocated => PathBuf::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum ExtensionVersion {
    Reported(String),
    #[default]
    Unreported,
}

impl From<String> for ExtensionVersion {
    fn from(manifest_version: String) -> Self {
        if manifest_version.is_empty() {
            ExtensionVersion::Unreported
        } else {
            ExtensionVersion::Reported(manifest_version)
        }
    }
}

impl From<ExtensionVersion> for String {
    fn from(extension_version: ExtensionVersion) -> Self {
        match extension_version {
            ExtensionVersion::Reported(manifest_version) => manifest_version,
            ExtensionVersion::Unreported => String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExtensionTraceLevel {
    Debug,
    Info,
    Warn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum ShellVersionAnswer {
    Answered { version: String },
    Unanswered { reason: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ExtensionFrame {
    Trace {
        level: ExtensionTraceLevel,
        event: String,
        details: String,
    },
    OpenPages {
        #[serde(default)]
        extension_version: ExtensionVersion,
        pages: serde_json::Value,
    },
    Download {
        download_id: BrowserDownloadId,
        file_name: String,
        #[serde(default, rename = "file_path")]
        file: DownloadedFile,
        #[serde(default)]
        origin: DownloadOrigin,
        stage: DownloadStage,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum HostFrame {
    ComponentVersions {
        host_version: String,
        shell: ShellVersionAnswer,
    },
    TabCommand {
        tab_id: BrowserTabId,
        command: TabCommand,
    },
    NewTabPlacement {
        placement: NewTabPlacement,
    },
    OpenWindow {
        context: NewWindowContext,
        page: NewWindowPage,
    },
    ReopenWindow,
    DownloadCommand {
        download_id: BrowserDownloadId,
        command: DownloadCommand,
    },
}

#[zbus::proxy(
    interface = "work.sottomano.BrowserPageReports1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/BrowserPageReports"
)]
pub trait BrowserPageReports1 {
    fn report_open_tabs(&self, tabs_json: &str) -> Result<(), ControlCallRefusal>;

    #[zbus(signal)]
    fn tab_command_requested(
        &self,
        browser_pid: ProcessId,
        tab_id: BrowserTabId,
        command: TabCommand,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    fn host_frame_requested(&self, browser_pid: ProcessId, frame_json: String) -> zbus::Result<()>;

    #[zbus(property)]
    fn new_tab_placement(&self) -> zbus::Result<NewTabPlacement>;

    #[zbus(property)]
    fn shell_version(&self) -> zbus::Result<String>;
}
