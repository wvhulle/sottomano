use std::collections::HashMap;

use sottomano_bus_contract::{
    browser_page_reports::{
        BrowserDownloadId, DownloadCommand, DownloadStage, DownloadedFile, HostFrame,
    },
    notification_ids::NotificationId,
    notification_outcome_signals::ActionInvoked,
    window_notifications::{
        BodyFormat, FocusedWindowPolicy, NotificationActionChoice, NotificationSeverity,
        NotifyRequest, ToastCategory, ToastExpiry, ToastProgress, ToastReply, ToastSound, ToastTag,
        ToastWindowTarget, WindowNotification,
    },
};
use tokio::{io::AsyncWrite, process::Command};

use crate::native_messaging_frames::{BrowserHostFailure, write_host_frame};

const BROWSER_PROGRAM: &str = "firefox";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DownloadToastAction {
    Cancel,
    Open,
    ShowInFolder,
}

impl DownloadToastAction {
    const fn action_key(self) -> &'static str {
        match self {
            DownloadToastAction::Cancel => "cancel",
            DownloadToastAction::Open => "open",
            DownloadToastAction::ShowInFolder => "show-in-folder",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            DownloadToastAction::Cancel => "Cancel",
            DownloadToastAction::Open => "Open",
            DownloadToastAction::ShowInFolder => "Show in folder",
        }
    }

    fn offered_at(stage: &DownloadStage, file: &DownloadedFile) -> Vec<Self> {
        match stage {
            DownloadStage::Started => vec![DownloadToastAction::Cancel],
            DownloadStage::Finished => match file {
                DownloadedFile::Saved(_) => {
                    vec![DownloadToastAction::Open, DownloadToastAction::ShowInFolder]
                }
                DownloadedFile::Unlocated => Vec::new(),
            },
            DownloadStage::Failed { .. } => Vec::new(),
        }
    }

    fn pressed(action_key: &str) -> Option<Self> {
        [
            DownloadToastAction::Cancel,
            DownloadToastAction::Open,
            DownloadToastAction::ShowInFolder,
        ]
        .into_iter()
        .find(|action| action.action_key() == action_key)
    }
}

pub struct ToastedDownload {
    pub download_id: BrowserDownloadId,
    pub file: DownloadedFile,
}

pub fn download_toast(
    download_id: BrowserDownloadId,
    file_name: &str,
    file: &DownloadedFile,
    stage: &DownloadStage,
) -> NotifyRequest {
    let (summary, body, severity, category) = match stage {
        DownloadStage::Started => (
            "Downloading",
            file_name.to_owned(),
            NotificationSeverity::Quiet,
            "transfer",
        ),
        DownloadStage::Finished => (
            "Downloaded",
            file_name.to_owned(),
            NotificationSeverity::Normal,
            "transfer.complete",
        ),
        DownloadStage::Failed { failure_reason } => (
            "Download failed",
            format!("{file_name}: {failure_reason}"),
            NotificationSeverity::Critical,
            "transfer.error",
        ),
    };
    NotifyRequest {
        notification: WindowNotification {
            summary: summary.to_owned(),
            body: BodyFormat::Literal.markup(&body),
            severity,
            program: BROWSER_PROGRAM.to_owned(),
            actions: DownloadToastAction::offered_at(stage, file)
                .into_iter()
                .map(|action| NotificationActionChoice {
                    key: action.action_key().to_owned(),
                    label: action.label().to_owned(),
                })
                .collect(),
            focused_window: FocusedWindowPolicy::Show,
        },
        format: BodyFormat::Literal,
        window: ToastWindowTarget::SenderWindow,
        tag: ToastTag::Tagged(format!("{BROWSER_PROGRAM}-download-{download_id}")),
        progress: ToastProgress::Unmeasured,
        reply: ToastReply::NotOffered,
        category: ToastCategory::Named(category.to_owned()),
        sound: match stage {
            DownloadStage::Started => ToastSound::Suppressed,
            DownloadStage::Finished | DownloadStage::Failed { .. } => ToastSound::ThemeDefault,
        },
        expiry: ToastExpiry::SeverityDefault,
    }
}

pub async fn follow_toast_action(
    invoked_action: ActionInvoked,
    toasted_downloads: &HashMap<NotificationId, ToastedDownload>,
    output: &mut (impl AsyncWrite + Unpin),
) -> Result<(), BrowserHostFailure> {
    let arguments = invoked_action.args()?;
    let Some(toasted_download) = toasted_downloads.get(&arguments.id) else {
        return Ok(());
    };
    let Some(pressed_action) = DownloadToastAction::pressed(&arguments.action_key) else {
        return Ok(());
    };
    let download_id = toasted_download.download_id;
    match pressed_action {
        DownloadToastAction::Cancel => {
            write_host_frame(
                output,
                &HostFrame::DownloadCommand {
                    download_id,
                    command: DownloadCommand::Cancel,
                },
            )
            .await
        }
        DownloadToastAction::ShowInFolder => {
            write_host_frame(
                output,
                &HostFrame::DownloadCommand {
                    download_id,
                    command: DownloadCommand::ShowInFolder,
                },
            )
            .await
        }
        DownloadToastAction::Open => {
            let DownloadedFile::Saved(saved_path) = &toasted_download.file else {
                return Ok(());
            };
            if let Err(open_failure) = Command::new("xdg-open").arg(saved_path).spawn() {
                eprintln!("sottomano-browser-host: xdg-open: {open_failure}");
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_toasts_share_one_tag_per_download() {
        let started = download_toast(
            BrowserDownloadId::from(9),
            "a.iso",
            &saved_file(),
            &DownloadStage::Started,
        );
        let finished = download_toast(
            BrowserDownloadId::from(9),
            "a.iso",
            &saved_file(),
            &DownloadStage::Finished,
        );
        assert_eq!(started.tag, finished.tag);
    }

    fn saved_file() -> DownloadedFile {
        DownloadedFile::Saved("/home/user/a.iso".into())
    }

    fn offered_action_keys(stage: &DownloadStage, file: &DownloadedFile) -> Vec<String> {
        download_toast(BrowserDownloadId::from(9), "a.iso", file, stage)
            .notification
            .actions
            .into_iter()
            .map(|action| action.key)
            .collect()
    }

    #[test]
    fn download_toasts_offer_actions_that_fit_their_stage() {
        assert_eq!(
            offered_action_keys(&DownloadStage::Started, &saved_file()),
            ["cancel"]
        );
        assert_eq!(
            offered_action_keys(&DownloadStage::Finished, &saved_file()),
            ["open", "show-in-folder"]
        );
        assert!(
            offered_action_keys(&DownloadStage::Finished, &DownloadedFile::Unlocated).is_empty()
        );
        assert!(
            offered_action_keys(
                &DownloadStage::Failed {
                    failure_reason: "NETWORK_FAILED".to_owned()
                },
                &saved_file()
            )
            .is_empty()
        );
    }
}
