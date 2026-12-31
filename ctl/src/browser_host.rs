use std::{pin::pin, process::ExitCode};

use futures::{StreamExt, future, stream};
use rustix::process::getppid;
use sottomano_bus_contract::{
    browser_page_reports::{
        BrowserPageReports1Proxy, DownloadStage, ExtensionFrame, HostFrame, HostFrameRequested,
        ShellVersionAnswer, TabCommandRequested,
    },
    bus_contract::{BROWSER_PAGE_REPORTS_PATH, BUS_NAME, ControlCallRefusal},
    notification_ids::NotificationId,
    notification_outcome_signals::{ActionInvoked, NotificationClosed, NotificationOutcomesProxy},
    window_notifications::{
        KeyedActionLabel, NotifyRequest, SenderBinding, ToastReplacement, WindowNotifications1Proxy,
    },
};
use sottomano_system_ids::ProcessId;
use tokio::io::{AsyncWrite, stdin, stdout};
use zbus::{Connection, fdo::PropertiesProxy, proxy::CacheProperties};

use crate::{
    download_toasts::{
        BROWSER_PROGRAM, ToastDismissal, ToastedDownload, ToastedDownloads, ToastedStage,
        download_toast, download_toast_tag, follow_closed_toast, follow_toast_action,
    },
    host_tracing::{install_host_tracing, log_extension_trace, log_extension_version},
    native_messaging_frames::{
        BrowserHostFailure, ExtensionInput, read_extension_input, write_host_frame,
    },
};

mod download_toasts;
mod host_tracing;
mod native_messaging_frames;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExtensionGreeting {
    Awaited,
    Logged,
}

enum HostEvent {
    Extension(Result<ExtensionInput, BrowserHostFailure>),
    TabCommand(TabCommandRequested),
    RequestedFrame(HostFrameRequested),
    HostStarted,
    NewTabPlacementStale,
    ShellArrived,
    ShellLeft,
    ToastAction(ActionInvoked),
    ToastClosed(NotificationClosed),
}

async fn show_download_toast(
    toast: NotifyRequest,
    notifications: &WindowNotifications1Proxy<'_>,
) -> Result<NotificationId, ControlCallRefusal> {
    let notification = &toast.notification;
    let offered_actions: Vec<KeyedActionLabel> = notification
        .actions
        .iter()
        .map(KeyedActionLabel::from)
        .collect();
    notifications
        .notify(
            &notification.program,
            &notification.summary,
            &notification.body,
            &offered_actions,
            toast.bus_hints(SenderBinding::Independent),
        )
        .await
}

async fn deliver_extension_frame(
    frame: ExtensionFrame,
    page_reports: &BrowserPageReports1Proxy<'_>,
    notifications: &WindowNotifications1Proxy<'_>,
    toasted_downloads: &mut ToastedDownloads,
    greeting: &mut ExtensionGreeting,
) -> Result<(), ControlCallRefusal> {
    let (download_id, file_name, file, origin, stage) = match frame {
        ExtensionFrame::Trace {
            level,
            event,
            details,
        } => {
            log_extension_trace(level, &event, &details);
            return Ok(());
        }
        ExtensionFrame::OpenPages {
            extension_version,
            pages,
        } => {
            if *greeting == ExtensionGreeting::Awaited {
                log_extension_version(&extension_version);
                *greeting = ExtensionGreeting::Logged;
            }
            return page_reports.report_open_tabs(&pages.to_string()).await;
        }
        ExtensionFrame::Download {
            download_id,
            file_name,
            file,
            origin,
            stage,
        } => (download_id, file_name, file, origin, stage),
    };
    tracing::debug!(?download_id, ?origin, ?stage, "download reported");
    let toasted_stage = match stage {
        DownloadStage::Started => return Ok(()),
        DownloadStage::Cancelled => {
            toasted_downloads.remove(&download_id);
            return notifications
                .close_tagged(BROWSER_PROGRAM, &download_toast_tag(download_id))
                .await;
        }
        DownloadStage::Running { received, total } => {
            if toasted_downloads
                .get(&download_id)
                .is_some_and(|shown| shown.dismissal == ToastDismissal::DismissedByUser)
            {
                return Ok(());
            }
            ToastedStage::Running { received, total }
        }
        DownloadStage::Finished => ToastedStage::Finished,
        DownloadStage::Failed { failure_reason } => ToastedStage::Failed { failure_reason },
    };
    let replacement = toasted_downloads
        .get(&download_id)
        .map_or(ToastReplacement::Fresh, |shown| {
            ToastReplacement::Replacing(shown.toast_id)
        });
    let toast = download_toast(
        download_id,
        &file_name,
        &file,
        origin,
        &toasted_stage,
        replacement,
    );
    let toast_id = show_download_toast(toast, notifications).await?;
    toasted_downloads.insert(
        download_id,
        ToastedDownload {
            toast_id,
            file,
            dismissal: ToastDismissal::Undismissed,
        },
    );
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HostProgress {
    Listening,
    ExtensionClosed,
}

async fn send_new_tab_placement(
    page_reports: &BrowserPageReports1Proxy<'_>,
    output: &mut (impl AsyncWrite + Unpin),
) -> Result<(), BrowserHostFailure> {
    match page_reports.new_tab_placement().await {
        Ok(placement) => {
            tracing::info!(?placement, "new tab placement sent");
            write_host_frame(output, &HostFrame::NewTabPlacement { placement }).await
        }
        Err(read_failure) => {
            tracing::warn!(error = %read_failure, "could not read the new tab placement");
            Ok(())
        }
    }
}

async fn send_component_versions(
    page_reports: &BrowserPageReports1Proxy<'_>,
    output: &mut (impl AsyncWrite + Unpin),
) -> Result<(), BrowserHostFailure> {
    let shell = match page_reports.shell_version().await {
        Ok(version) => ShellVersionAnswer::Answered { version },
        Err(read_failure) => ShellVersionAnswer::Unanswered {
            reason: read_failure.to_string(),
        },
    };
    tracing::info!(?shell, "component versions sent");
    write_host_frame(
        output,
        &HostFrame::ComponentVersions {
            host_version: env!("CARGO_PKG_VERSION").to_owned(),
            shell,
        },
    )
    .await
}

async fn follow_host_event(
    host_event: HostEvent,
    browser_pid: ProcessId,
    page_reports: &BrowserPageReports1Proxy<'_>,
    notifications: &WindowNotifications1Proxy<'_>,
    toasted_downloads: &mut ToastedDownloads,
    greeting: &mut ExtensionGreeting,
    output: &mut (impl AsyncWrite + Unpin),
) -> Result<HostProgress, BrowserHostFailure> {
    match host_event {
        HostEvent::Extension(extension_input) => {
            let frame = match extension_input? {
                ExtensionInput::Frame(frame) => frame,
                ExtensionInput::Undecodable(decoding_failure) => {
                    tracing::warn!(error = %decoding_failure, "skipped an undecodable extension frame");
                    return Ok(HostProgress::Listening);
                }
                ExtensionInput::Closed => return Ok(HostProgress::ExtensionClosed),
            };
            if let Err(delivery_failure) = deliver_extension_frame(
                frame,
                page_reports,
                notifications,
                toasted_downloads,
                greeting,
            )
            .await
            {
                tracing::warn!(error = %delivery_failure, "the shell refused an extension frame");
            }
        }
        HostEvent::TabCommand(tab_command) => {
            let arguments = tab_command.args()?;
            if arguments.browser_pid == browser_pid {
                write_host_frame(
                    output,
                    &HostFrame::TabCommand {
                        tab_id: arguments.tab_id,
                        command: arguments.command,
                    },
                )
                .await?;
            }
        }
        HostEvent::RequestedFrame(requested_frame) => {
            let arguments = requested_frame.args()?;
            if arguments.browser_pid == browser_pid {
                match serde_json::from_str::<HostFrame>(&arguments.frame_json) {
                    Ok(host_frame) => write_host_frame(output, &host_frame).await?,
                    Err(decoding_failure) => {
                        tracing::warn!(error = %decoding_failure, "skipped an undecodable shell frame");
                    }
                }
            }
        }
        HostEvent::NewTabPlacementStale => send_new_tab_placement(page_reports, output).await?,
        HostEvent::HostStarted => {
            send_component_versions(page_reports, output).await?;
            send_new_tab_placement(page_reports, output).await?;
        }
        HostEvent::ShellLeft => {
            tracing::info!("the shell left the bus");
            send_component_versions(page_reports, output).await?;
        }
        HostEvent::ShellArrived => {
            tracing::info!("the shell joined the bus");
            toasted_downloads.clear();
            send_component_versions(page_reports, output).await?;
            send_new_tab_placement(page_reports, output).await?;
        }
        HostEvent::ToastAction(invoked_action) => {
            follow_toast_action(invoked_action, toasted_downloads, output).await?;
        }
        HostEvent::ToastClosed(closed_toast) => {
            follow_closed_toast(&closed_toast, toasted_downloads)?;
        }
    }
    Ok(HostProgress::Listening)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    install_host_tracing();
    match serve_browser().await {
        Ok(()) => {
            tracing::info!("the browser closed the connection");
            ExitCode::SUCCESS
        }
        Err(host_failure) => {
            tracing::error!(error = %host_failure, "browser host stopped");
            ExitCode::FAILURE
        }
    }
}

async fn serve_browser() -> Result<(), BrowserHostFailure> {
    let connection = Connection::session().await?;
    let Some(browser_pid) = getppid().map(ProcessId::from) else {
        return Err(BrowserHostFailure::Orphaned);
    };
    tracing::info!(
        host_version = env!("CARGO_PKG_VERSION"),
        %browser_pid,
        "browser host started"
    );
    let page_reports = BrowserPageReports1Proxy::builder(&connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let notifications = WindowNotifications1Proxy::builder(&connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let page_report_properties = PropertiesProxy::builder(&connection)
        .destination(BUS_NAME)
        .path(BROWSER_PAGE_REPORTS_PATH)
        .build()
        .await?;
    let notification_outcomes = NotificationOutcomesProxy::builder(&connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;

    let extension_inputs = stream::unfold(stdin(), |mut input| async move {
        let extension_input = read_extension_input(&mut input).await;
        Some((HostEvent::Extension(extension_input), input))
    });
    let tab_commands = page_reports
        .receive_tab_command_requested()
        .await?
        .map(HostEvent::TabCommand);
    let requested_frames = page_reports
        .receive_host_frame_requested()
        .await?
        .map(HostEvent::RequestedFrame);
    let placement_changes = page_report_properties
        .receive_properties_changed()
        .await?
        .map(|_| HostEvent::NewTabPlacementStale);
    let shell_presence_changes =
        page_reports
            .inner()
            .receive_owner_changed()
            .await?
            .map(|shell_owner| match shell_owner {
                Some(_) => HostEvent::ShellArrived,
                None => HostEvent::ShellLeft,
            });
    let toast_actions = notification_outcomes
        .receive_action_invoked()
        .await?
        .map(HostEvent::ToastAction);
    let closed_toasts = notification_outcomes
        .receive_notification_closed()
        .await?
        .map(HostEvent::ToastClosed);
    let mut host_events = pin!(stream::once(future::ready(HostEvent::HostStarted)).chain(
        stream::select(
            stream::select(
                extension_inputs,
                stream::select(toast_actions, closed_toasts)
            ),
            stream::select(
                stream::select(tab_commands, requested_frames),
                stream::select(placement_changes, shell_presence_changes),
            ),
        )
    ));

    let mut output = stdout();
    let mut toasted_downloads = ToastedDownloads::new();
    let mut greeting = ExtensionGreeting::Awaited;
    while let Some(host_event) = host_events.next().await {
        let progress = follow_host_event(
            host_event,
            browser_pid,
            &page_reports,
            &notifications,
            &mut toasted_downloads,
            &mut greeting,
            &mut output,
        )
        .await?;
        if progress == HostProgress::ExtensionClosed {
            return Ok(());
        }
    }
    Ok(())
}
