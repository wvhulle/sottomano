use std::pin::pin;

use futures::{StreamExt, future, stream};
use rustix::process::getppid;
use sottomano_bus_contract::{
    browser_page_reports::{
        BrowserPageReports1Proxy, DownloadStage, ExtensionFrame, HostFrame, HostFrameRequested,
        TabCommandRequested,
    },
    bus_contract::{BROWSER_PAGE_REPORTS_PATH, BUS_NAME, ControlCallRefusal},
    notification_ids::NotificationId,
    notification_outcome_signals::{ActionInvoked, NotificationClosed, NotificationOutcomesProxy},
    window_notifications::{
        NotifyRequest, SenderBinding, ToastReplacement, WindowNotifications1Proxy,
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
    native_messaging_frames::{
        BrowserHostFailure, ExtensionInput, read_extension_input, write_host_frame,
    },
};

mod download_toasts;
mod native_messaging_frames;

enum HostEvent {
    Extension(Result<ExtensionInput, BrowserHostFailure>),
    TabCommand(TabCommandRequested),
    RequestedFrame(HostFrameRequested),
    NewTabPlacementStale,
    ShellArrived,
    ToastAction(ActionInvoked),
    ToastClosed(NotificationClosed),
}

async fn show_download_toast(
    toast: NotifyRequest,
    notifications: &WindowNotifications1Proxy<'_>,
) -> Result<NotificationId, ControlCallRefusal> {
    let notification = &toast.notification;
    notifications
        .notify(
            &notification.program,
            &notification.summary,
            &notification.body,
            &notification.actions,
            toast.bus_hints(SenderBinding::Independent),
        )
        .await
}

async fn deliver_extension_frame(
    frame: ExtensionFrame,
    page_reports: &BrowserPageReports1Proxy<'_>,
    notifications: &WindowNotifications1Proxy<'_>,
    toasted_downloads: &mut ToastedDownloads,
) -> Result<(), ControlCallRefusal> {
    let (download_id, file_name, file, origin, stage) = match frame {
        ExtensionFrame::OpenPages { pages } => {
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
        Ok(placement) => write_host_frame(output, &HostFrame::NewTabPlacement { placement }).await,
        Err(read_failure) => {
            eprintln!("sottomano-browser-host: new tab placement: {read_failure}");
            Ok(())
        }
    }
}

async fn follow_host_event(
    host_event: HostEvent,
    browser_pid: ProcessId,
    page_reports: &BrowserPageReports1Proxy<'_>,
    notifications: &WindowNotifications1Proxy<'_>,
    toasted_downloads: &mut ToastedDownloads,
    output: &mut (impl AsyncWrite + Unpin),
) -> Result<HostProgress, BrowserHostFailure> {
    match host_event {
        HostEvent::Extension(extension_input) => {
            let ExtensionInput::Frame(frame) = extension_input? else {
                return Ok(HostProgress::ExtensionClosed);
            };
            if let Err(delivery_failure) =
                deliver_extension_frame(frame, page_reports, notifications, toasted_downloads).await
            {
                eprintln!("sottomano-browser-host: {delivery_failure}");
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
                        eprintln!("sottomano-browser-host: requested frame: {decoding_failure}");
                    }
                }
            }
        }
        HostEvent::NewTabPlacementStale => send_new_tab_placement(page_reports, output).await?,
        HostEvent::ShellArrived => {
            toasted_downloads.clear();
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
async fn main() -> Result<(), BrowserHostFailure> {
    let connection = Connection::session().await?;
    let Some(browser_pid) = getppid().map(ProcessId::from) else {
        return Err(BrowserHostFailure::Orphaned);
    };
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
    let shell_arrivals = page_reports
        .inner()
        .receive_owner_changed()
        .await?
        .filter_map(|shell_owner| future::ready(shell_owner.map(|_| HostEvent::ShellArrived)));
    let toast_actions = notification_outcomes
        .receive_action_invoked()
        .await?
        .map(HostEvent::ToastAction);
    let closed_toasts = notification_outcomes
        .receive_notification_closed()
        .await?
        .map(HostEvent::ToastClosed);
    let mut host_events = pin!(
        stream::once(future::ready(HostEvent::NewTabPlacementStale)).chain(stream::select(
            stream::select(
                extension_inputs,
                stream::select(toast_actions, closed_toasts)
            ),
            stream::select(
                stream::select(tab_commands, requested_frames),
                stream::select(placement_changes, shell_arrivals),
            ),
        ))
    );

    let mut output = stdout();
    let mut toasted_downloads = ToastedDownloads::new();
    while let Some(host_event) = host_events.next().await {
        let progress = follow_host_event(
            host_event,
            browser_pid,
            &page_reports,
            &notifications,
            &mut toasted_downloads,
            &mut output,
        )
        .await?;
        if progress == HostProgress::ExtensionClosed {
            return Ok(());
        }
    }
    Ok(())
}
