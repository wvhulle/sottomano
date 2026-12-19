use std::fmt;

use bytesize::ByteSize;
use serde::Deserialize;
pub use sottomano_ctl::browser_page_reports::PageLoad;
use sottomano_ctl::browser_page_reports::{DownloadCount, ReportedCaptures, ReportedDownloads};

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum PageAddress {
    Linked(String),
    #[default]
    Missing,
}

impl From<String> for PageAddress {
    fn from(url: String) -> Self {
        if url.is_empty() {
            PageAddress::Missing
        } else {
            PageAddress::Linked(url)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaptureActivity {
    #[default]
    Idle,
    Capturing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(from = "ReportedCaptures")]
pub struct DeviceCaptures {
    pub camera: CaptureActivity,
    pub microphone: CaptureActivity,
    pub screen: CaptureActivity,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TabAttention {
    Requested,
    #[default]
    Calm,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TabResidence {
    #[default]
    Loaded,
    Unloaded,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScreenShare {
    #[default]
    Off,
    Screen,
    Window,
    Application,
}

impl ScreenShare {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            ScreenShare::Off => "nothing",
            ScreenShare::Screen => "the screen",
            ScreenShare::Window => "a window",
            ScreenShare::Application => "an application",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct ZoomPercent(pub u16);

impl ZoomPercent {
    pub const ACTUAL_SIZE: Self = ZoomPercent(100);
}

impl Default for ZoomPercent {
    fn default() -> Self {
        Self::ACTUAL_SIZE
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReaderMode {
    On,
    Off,
    #[default]
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizedDownloads {
    pub received: ByteSize,
    pub total: ByteSize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "ReportedDownloads")]
pub enum PageDownloads {
    #[default]
    Idle,
    Unsized {
        received: ByteSize,
    },
    Sized(SizedDownloads),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CaptureDevice {
    Camera,
    Microphone,
    Screen,
}

impl CaptureDevice {
    pub const ALL: [Self; 3] = [Self::Camera, Self::Microphone, Self::Screen];
}

impl fmt::Display for CaptureDevice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            CaptureDevice::Camera => "camera",
            CaptureDevice::Microphone => "microphone",
            CaptureDevice::Screen => "screen",
        })
    }
}

fn capture_activity(capturing: bool) -> CaptureActivity {
    if capturing {
        CaptureActivity::Capturing
    } else {
        CaptureActivity::Idle
    }
}

impl From<ReportedCaptures> for DeviceCaptures {
    fn from(reported_captures: ReportedCaptures) -> Self {
        Self {
            camera: capture_activity(reported_captures.camera),
            microphone: capture_activity(reported_captures.microphone),
            screen: capture_activity(reported_captures.screen),
        }
    }
}

impl From<ReportedDownloads> for PageDownloads {
    fn from(reported_downloads: ReportedDownloads) -> Self {
        let received = reported_downloads.received;
        if reported_downloads.active == DownloadCount(0) {
            return PageDownloads::Idle;
        }
        if reported_downloads.total == ByteSize::b(0) {
            return PageDownloads::Unsized { received };
        }
        PageDownloads::Sized(SizedDownloads {
            received,
            total: reported_downloads.total,
        })
    }
}

impl DeviceCaptures {
    #[must_use]
    pub fn activity(self, device: CaptureDevice) -> CaptureActivity {
        match device {
            CaptureDevice::Camera => self.camera,
            CaptureDevice::Microphone => self.microphone,
            CaptureDevice::Screen => self.screen,
        }
    }

    #[must_use]
    pub fn capturing_devices(self) -> Vec<CaptureDevice> {
        CaptureDevice::ALL
            .into_iter()
            .filter(|device| self.activity(*device) == CaptureActivity::Capturing)
            .collect()
    }
}

impl SizedDownloads {
    #[must_use]
    pub fn received_per_mille(self) -> u16 {
        let per_mille =
            u128::from(self.received.as_u64()) * 1000 / u128::from(self.total.as_u64().max(1));
        u16::try_from(per_mille.min(1000)).expect("a share clamped to 1000 fits in u16")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn downloading_page(active: u32, received: ByteSize, total: ByteSize) -> ReportedDownloads {
        ReportedDownloads {
            active: DownloadCount(active),
            received,
            total,
        }
    }

    #[test]
    fn no_active_download_reads_as_idle() {
        assert_eq!(
            PageDownloads::from(downloading_page(0, ByteSize::b(10), ByteSize::b(100))),
            PageDownloads::Idle
        );
    }

    #[test]
    fn download_without_total_reads_as_unsized() {
        assert_eq!(
            PageDownloads::from(downloading_page(1, ByteSize::b(10), ByteSize::b(0))),
            PageDownloads::Unsized {
                received: ByteSize::b(10)
            }
        );
    }

    #[test]
    fn sized_download_reports_its_share_received() {
        let PageDownloads::Sized(sized_downloads) =
            PageDownloads::from(downloading_page(1, ByteSize::b(250), ByteSize::b(1000)))
        else {
            panic!("expected a sized download");
        };
        assert_eq!(sized_downloads.received_per_mille(), 250);
    }

    #[test]
    fn capturing_devices_are_named_in_order() {
        let reported_captures = ReportedCaptures {
            camera: true,
            screen: true,
            ..ReportedCaptures::default()
        };
        assert_eq!(
            DeviceCaptures::from(reported_captures).capturing_devices(),
            vec![CaptureDevice::Camera, CaptureDevice::Screen]
        );
    }
}
