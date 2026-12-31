use std::collections::HashMap;

use bytesize::ByteSize;
use sottomano_bus_contract::{
    browser_page_reports::{
        BrowserDownloadId, DownloadCommand, DownloadOrigin, DownloadedFile, HostFrame,
    },
    notification_ids::{CloseReason, NotificationId},
    notification_outcome_signals::{ActionInvoked, NotificationClosed},
    window_notifications::{
        BodyFormat, FocusedWindowPolicy, NotificationActionChoice, NotificationSeverity,
        NotifyRequest, ToastCategory, ToastExpiry, ToastProgress, ToastReplacement, ToastReply,
        ToastSound, ToastTag, ToastWindowTarget, WindowNotification,
        action_meanings::{ActionMeaning, ActionMeaningSource},
    },
};
use tokio::{io::AsyncWrite, process::Command};

use crate::native_messaging_frames::{BrowserHostFailure, write_host_frame};

pub const BROWSER_PROGRAM: &str = "firefox";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToastedStage {
    Running { received: ByteSize, total: ByteSize },
    Finished,
    Failed { failure_reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DownloadToastAction {
    Cancel,
    Retry,
    Open,
    ShowInFolder,
}

impl DownloadToastAction {
    const fn action_key(self) -> &'static str {
        match self {
            DownloadToastAction::Cancel => "cancel",
            DownloadToastAction::Retry => "retry",
            DownloadToastAction::Open => "open",
            DownloadToastAction::ShowInFolder => "show-in-folder",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            DownloadToastAction::Cancel => "Cancel",
            DownloadToastAction::Retry => "Retry",
            DownloadToastAction::Open => "Open",
            DownloadToastAction::ShowInFolder => "Show in folder",
        }
    }

    const fn meaning(self) -> ActionMeaning {
        match self {
            DownloadToastAction::Cancel => ActionMeaning::Cancel,
            DownloadToastAction::Retry => ActionMeaning::Retry,
            DownloadToastAction::Open => ActionMeaning::Open,
            DownloadToastAction::ShowInFolder => ActionMeaning::ShowInFolder,
        }
    }

    fn offered_at(toasted_stage: &ToastedStage, file: &DownloadedFile) -> Vec<Self> {
        match toasted_stage {
            ToastedStage::Running { .. } => vec![DownloadToastAction::Cancel],
            ToastedStage::Finished => match file {
                DownloadedFile::Saved(_) => {
                    vec![DownloadToastAction::Open, DownloadToastAction::ShowInFolder]
                }
                DownloadedFile::Unlocated => Vec::new(),
            },
            ToastedStage::Failed { .. } => vec![DownloadToastAction::Retry],
        }
    }

    fn pressed(action_key: &str) -> Option<Self> {
        [
            DownloadToastAction::Cancel,
            DownloadToastAction::Retry,
            DownloadToastAction::Open,
            DownloadToastAction::ShowInFolder,
        ]
        .into_iter()
        .find(|action| action.action_key() == action_key)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastDismissal {
    Undismissed,
    DismissedByUser,
}

pub struct ToastedDownload {
    pub toast_id: NotificationId,
    pub file: DownloadedFile,
    pub dismissal: ToastDismissal,
}

pub type ToastedDownloads = HashMap<BrowserDownloadId, ToastedDownload>;

pub fn download_toast_tag(download_id: BrowserDownloadId) -> String {
    format!("{BROWSER_PROGRAM}-download-{download_id}")
}

fn received_percent(received: ByteSize, total: ByteSize) -> ToastProgress {
    (u128::from(received.as_u64()) * 100)
        .checked_div(u128::from(total.as_u64()))
        .map_or(ToastProgress::Unmeasured, |percent| {
            ToastProgress::Percent(u8::try_from(percent.min(100)).unwrap_or(100))
        })
}

pub fn download_toast(
    download_id: BrowserDownloadId,
    file_name: &str,
    file: &DownloadedFile,
    origin: DownloadOrigin,
    toasted_stage: &ToastedStage,
    replacement: ToastReplacement,
) -> NotifyRequest {
    let (summary, body, severity, category) = match toasted_stage {
        ToastedStage::Running { received, total } => (
            match received_percent(*received, *total) {
                ToastProgress::Percent(_) => format!("Downloading {received} of {total}"),
                ToastProgress::Unmeasured => format!("Downloading {received}"),
            },
            file_name.to_owned(),
            NotificationSeverity::Quiet,
            "transfer",
        ),
        ToastedStage::Finished => (
            "Downloaded".to_owned(),
            file_name.to_owned(),
            NotificationSeverity::Normal,
            "transfer.complete",
        ),
        ToastedStage::Failed { failure_reason } => (
            "Download failed".to_owned(),
            format!("{file_name}: {failure_reason}"),
            NotificationSeverity::Critical,
            "transfer.error",
        ),
    };
    NotifyRequest {
        notification: WindowNotification {
            summary,
            body: BodyFormat::Literal.markup(&body),
            severity,
            program: BROWSER_PROGRAM.to_owned(),
            actions: DownloadToastAction::offered_at(toasted_stage, file)
                .into_iter()
                .map(|action| NotificationActionChoice {
                    key: action.action_key().to_owned(),
                    label: action.label().to_owned(),
                    meaning: ActionMeaningSource::Stated(action.meaning()),
                })
                .collect(),
            focused_window: FocusedWindowPolicy::Show,
        },
        format: BodyFormat::Literal,
        window: match origin {
            DownloadOrigin::Window { window_id } => ToastWindowTarget::BrowserWindow(window_id),
            DownloadOrigin::Unreported => ToastWindowTarget::SenderWindow,
        },
        tag: ToastTag::Tagged(download_toast_tag(download_id)),
        progress: match toasted_stage {
            ToastedStage::Running { received, total } => received_percent(*received, *total),
            ToastedStage::Finished | ToastedStage::Failed { .. } => ToastProgress::Unmeasured,
        },
        reply: ToastReply::NotOffered,
        category: ToastCategory::Named(category.to_owned()),
        sound: match toasted_stage {
            ToastedStage::Running { .. } => ToastSound::Suppressed,
            ToastedStage::Finished | ToastedStage::Failed { .. } => ToastSound::ThemeDefault,
        },
        expiry: ToastExpiry::SeverityDefault,
        replacement,
    }
}

pub fn follow_closed_toast(
    closed_toast: &NotificationClosed,
    toasted_downloads: &mut ToastedDownloads,
) -> Result<(), BrowserHostFailure> {
    let arguments = closed_toast.args()?;
    if arguments.reason == CloseReason::Dismissed {
        toasted_downloads
            .values_mut()
            .filter(|toasted_download| toasted_download.toast_id == arguments.id)
            .for_each(|toasted_download| {
                toasted_download.dismissal = ToastDismissal::DismissedByUser;
            });
    }
    Ok(())
}

pub async fn follow_toast_action(
    invoked_action: ActionInvoked,
    toasted_downloads: &mut ToastedDownloads,
    output: &mut (impl AsyncWrite + Unpin),
) -> Result<(), BrowserHostFailure> {
    let arguments = invoked_action.args()?;
    let Some((&download_id, toasted_download)) = toasted_downloads
        .iter()
        .find(|(_, toasted_download)| toasted_download.toast_id == arguments.id)
    else {
        return Ok(());
    };
    let Some(pressed_action) = DownloadToastAction::pressed(&arguments.action_key) else {
        return Ok(());
    };
    tracing::info!(
        ?download_id,
        action = %arguments.action_key,
        "download toast button pressed"
    );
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
        DownloadToastAction::Retry => {
            toasted_downloads.remove(&download_id);
            write_host_frame(
                output,
                &HostFrame::DownloadCommand {
                    download_id,
                    command: DownloadCommand::Retry,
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
                tracing::warn!(error = %open_failure, "could not start xdg-open");
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use sottomano_bus_contract::browser_page_reports::BrowserWindowId;

    use super::*;

    const HALFWAY: ToastedStage = ToastedStage::Running {
        received: ByteSize::b(500),
        total: ByteSize::b(1000),
    };

    fn saved_file() -> DownloadedFile {
        DownloadedFile::Saved("/home/user/a.iso".into())
    }

    fn toast_at(toasted_stage: &ToastedStage, file: &DownloadedFile) -> NotifyRequest {
        download_toast(
            BrowserDownloadId::from(9),
            "a.iso",
            file,
            DownloadOrigin::Window {
                window_id: BrowserWindowId::from(17),
            },
            toasted_stage,
            ToastReplacement::Fresh,
        )
    }

    fn offered_action_keys(toasted_stage: &ToastedStage, file: &DownloadedFile) -> Vec<String> {
        toast_at(toasted_stage, file)
            .notification
            .actions
            .into_iter()
            .map(|action| action.key)
            .collect()
    }

    #[test]
    fn download_toasts_offer_actions_that_fit_their_stage() {
        assert_eq!(offered_action_keys(&HALFWAY, &saved_file()), ["cancel"]);
        assert_eq!(
            offered_action_keys(&ToastedStage::Finished, &saved_file()),
            ["open", "show-in-folder"]
        );
        assert!(
            offered_action_keys(&ToastedStage::Finished, &DownloadedFile::Unlocated).is_empty()
        );
        assert_eq!(
            offered_action_keys(
                &ToastedStage::Failed {
                    failure_reason: "NETWORK_FAILED".to_owned()
                },
                &saved_file()
            ),
            ["retry"]
        );
    }

    #[test]
    fn a_running_download_shows_silent_progress_on_its_window() {
        let toast = toast_at(&HALFWAY, &saved_file());
        assert_eq!(toast.progress, ToastProgress::Percent(50));
        assert_eq!(toast.sound, ToastSound::Suppressed);
        assert_eq!(
            toast.window,
            ToastWindowTarget::BrowserWindow(BrowserWindowId::from(17))
        );
    }

    #[test]
    fn a_download_of_unknown_size_shows_no_bar() {
        let toast = toast_at(
            &ToastedStage::Running {
                received: ByteSize::b(500),
                total: ByteSize::b(0),
            },
            &saved_file(),
        );
        assert_eq!(toast.progress, ToastProgress::Unmeasured);
    }

    #[test]
    fn every_stage_of_a_download_shares_one_tag() {
        assert_eq!(
            toast_at(&HALFWAY, &saved_file()).tag,
            toast_at(&ToastedStage::Finished, &saved_file()).tag
        );
    }
}
