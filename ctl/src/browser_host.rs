use std::{
    io::{self, ErrorKind},
    pin::pin,
};

use futures::{StreamExt, future, stream};
use rustix::process::getppid;
use sottomano_bus_contract::{
    browser_page_reports::{
        BrowserDownloadId, BrowserPageReports1Proxy, DownloadStage, ExtensionFrame, HostFrame,
        TabCommandRequested,
    },
    bus_contract::{BROWSER_PAGE_REPORTS_PATH, BUS_NAME, ControlCallRefusal},
    window_notifications::{
        BodyFormat, FocusedWindowPolicy, NotificationSeverity, NotifyRequest, SenderBinding,
        ToastCategory, ToastExpiry, ToastProgress, ToastReply, ToastSound, ToastTag,
        ToastWindowTarget, WindowNotification, WindowNotifications1Proxy,
    },
};
use sottomano_system_ids::ProcessId;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, stdin, stdout};
use zbus::{Connection, fdo::PropertiesProxy, proxy::CacheProperties};

const BROWSER_PROGRAM: &str = "firefox";

#[derive(Debug, thiserror::Error)]
enum BrowserHostFailure {
    #[error("session bus: {0}")]
    Bus(#[from] zbus::Error),
    #[error("native messaging stream: {0}")]
    Stream(#[from] io::Error),
    #[error("native messaging frame: {0}")]
    Frame(#[from] serde_json::Error),
    #[error("native messaging frame of {0} bytes does not fit in memory")]
    OversizedFrame(u32),
    #[error("started without a parent browser")]
    Orphaned,
}

enum ExtensionInput {
    Frame(ExtensionFrame),
    Closed,
}

async fn read_extension_input(
    input: &mut (impl AsyncRead + Unpin),
) -> Result<ExtensionInput, BrowserHostFailure> {
    let frame_length = match input.read_u32_le().await {
        Ok(frame_length) => frame_length,
        Err(read_failure) if read_failure.kind() == ErrorKind::UnexpectedEof => {
            return Ok(ExtensionInput::Closed);
        }
        Err(read_failure) => return Err(read_failure.into()),
    };
    let frame_size = usize::try_from(frame_length)
        .map_err(|_| BrowserHostFailure::OversizedFrame(frame_length))?;
    let mut frame_bytes = vec![0; frame_size];
    input.read_exact(&mut frame_bytes).await?;
    Ok(ExtensionInput::Frame(serde_json::from_slice(&frame_bytes)?))
}

async fn write_host_frame(
    output: &mut (impl AsyncWrite + Unpin),
    frame: &HostFrame,
) -> Result<(), BrowserHostFailure> {
    let frame_bytes = serde_json::to_vec(frame)?;
    let frame_length = u32::try_from(frame_bytes.len())
        .map_err(|_| BrowserHostFailure::OversizedFrame(u32::MAX))?;
    output.write_u32_le(frame_length).await?;
    output.write_all(&frame_bytes).await?;
    output.flush().await?;
    Ok(())
}

fn download_toast(
    download_id: BrowserDownloadId,
    file_name: &str,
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
            actions: Vec::new(),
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

async fn deliver_extension_frame(
    frame: ExtensionFrame,
    page_reports: &BrowserPageReports1Proxy<'_>,
    notifications: &WindowNotifications1Proxy<'_>,
) -> Result<(), ControlCallRefusal> {
    match frame {
        ExtensionFrame::OpenPages { pages } => {
            page_reports.report_open_tabs(&pages.to_string()).await
        }
        ExtensionFrame::Download {
            download_id,
            file_name,
            stage,
        } => {
            let toast = download_toast(download_id, &file_name, &stage);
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
                .map(drop)
        }
    }
}

async fn forward_extension_frames(
    page_reports: &BrowserPageReports1Proxy<'_>,
    notifications: &WindowNotifications1Proxy<'_>,
) -> Result<(), BrowserHostFailure> {
    let mut input = stdin();
    loop {
        let ExtensionInput::Frame(frame) = read_extension_input(&mut input).await? else {
            return Ok(());
        };
        if let Err(delivery_failure) =
            deliver_extension_frame(frame, page_reports, notifications).await
        {
            eprintln!("sottomano-browser-host: {delivery_failure}");
        }
    }
}

enum ShellSignal {
    TabCommand(TabCommandRequested),
    NewTabPlacementStale,
}

async fn relay_shell_signals(
    page_reports: &BrowserPageReports1Proxy<'_>,
    page_report_properties: &PropertiesProxy<'_>,
    browser_pid: ProcessId,
) -> Result<(), BrowserHostFailure> {
    let tab_commands = page_reports
        .receive_tab_command_requested()
        .await?
        .map(ShellSignal::TabCommand);
    let placement_changes = page_report_properties
        .receive_properties_changed()
        .await?
        .map(|_| ShellSignal::NewTabPlacementStale);
    let shell_arrivals = page_reports
        .inner()
        .receive_owner_changed()
        .await?
        .filter_map(|shell_owner| {
            future::ready(shell_owner.map(|_| ShellSignal::NewTabPlacementStale))
        });
    let mut shell_signals = pin!(
        stream::once(future::ready(ShellSignal::NewTabPlacementStale)).chain(stream::select(
            stream::select(tab_commands, placement_changes),
            shell_arrivals,
        ))
    );
    let mut output = stdout();
    while let Some(shell_signal) = shell_signals.next().await {
        match shell_signal {
            ShellSignal::TabCommand(tab_command) => {
                let arguments = tab_command.args()?;
                if arguments.browser_pid != browser_pid {
                    continue;
                }
                write_host_frame(
                    &mut output,
                    &HostFrame::TabCommand {
                        tab_id: arguments.tab_id,
                        command: arguments.command,
                    },
                )
                .await?;
            }
            ShellSignal::NewTabPlacementStale => match page_reports.new_tab_placement().await {
                Ok(placement) => {
                    write_host_frame(&mut output, &HostFrame::NewTabPlacement { placement })
                        .await?;
                }
                Err(read_failure) => {
                    eprintln!("sottomano-browser-host: new tab placement: {read_failure}");
                }
            },
        }
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), BrowserHostFailure> {
    let connection = Connection::session().await?;
    let page_reports = BrowserPageReports1Proxy::builder(&connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let page_report_properties = PropertiesProxy::builder(&connection)
        .destination(BUS_NAME)
        .path(BROWSER_PAGE_REPORTS_PATH)
        .build()
        .await?;
    let notifications = WindowNotifications1Proxy::builder(&connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let Some(browser_pid) = getppid().map(ProcessId::from) else {
        return Err(BrowserHostFailure::Orphaned);
    };
    tokio::select! {
        forwarded = forward_extension_frames(&page_reports, &notifications) => forwarded,
        relayed = relay_shell_signals(&page_reports, &page_report_properties, browser_pid) => relayed,
    }
}

#[cfg(test)]
mod tests {
    use sottomano_bus_contract::browser_page_reports::{BrowserTabId, NewTabPlacement, TabCommand};

    use super::*;

    fn framed(json_text: &str) -> Vec<u8> {
        let mut frame_bytes = u32::try_from(json_text.len())
            .unwrap()
            .to_le_bytes()
            .to_vec();
        frame_bytes.extend_from_slice(json_text.as_bytes());
        frame_bytes
    }

    #[tokio::test]
    async fn open_pages_frame_forwards_its_tabs_unparsed() {
        let json_text = r#"{"kind":"open-pages","pages":[{"tab_id":7,"window_title":"Issues"}]}"#;
        let frame_bytes = framed(json_text);
        let ExtensionInput::Frame(ExtensionFrame::OpenPages { pages }) =
            read_extension_input(&mut frame_bytes.as_slice())
                .await
                .unwrap()
        else {
            panic!("expected an open-pages frame");
        };
        assert_eq!(
            pages.to_string(),
            r#"[{"tab_id":7,"window_title":"Issues"}]"#
        );
    }

    #[tokio::test]
    async fn failed_download_frame_decodes_with_reason() {
        let json_text = r#"{"kind":"download","download_id":3,"file_name":"a.iso","stage":{"failed":{"failure_reason":"NETWORK_FAILED"}}}"#;
        let frame_bytes = framed(json_text);
        let ExtensionInput::Frame(frame) = read_extension_input(&mut frame_bytes.as_slice())
            .await
            .unwrap()
        else {
            panic!("expected a frame");
        };
        assert_eq!(
            frame,
            ExtensionFrame::Download {
                download_id: BrowserDownloadId::from(3),
                file_name: "a.iso".to_owned(),
                stage: DownloadStage::Failed {
                    failure_reason: "NETWORK_FAILED".to_owned(),
                },
            }
        );
    }

    #[tokio::test]
    async fn empty_input_reads_as_closed() {
        let empty_input: &[u8] = &[];
        assert!(matches!(
            read_extension_input(&mut &*empty_input).await.unwrap(),
            ExtensionInput::Closed
        ));
    }

    #[tokio::test]
    async fn host_frame_is_length_prefixed_json() {
        let mut written = Vec::new();
        write_host_frame(
            &mut written,
            &HostFrame::TabCommand {
                tab_id: BrowserTabId::from(4),
                command: TabCommand::Mute,
            },
        )
        .await
        .unwrap();
        assert_eq!(
            written,
            framed(r#"{"kind":"tab-command","tab_id":4,"command":"mute"}"#)
        );
    }

    #[tokio::test]
    async fn new_tab_placement_frame_names_the_placement() {
        let mut written = Vec::new();
        write_host_frame(
            &mut written,
            &HostFrame::NewTabPlacement {
                placement: NewTabPlacement::OwnWindow,
            },
        )
        .await
        .unwrap();
        assert_eq!(
            written,
            framed(r#"{"kind":"new-tab-placement","placement":"own-window"}"#)
        );
    }

    #[test]
    fn download_toasts_share_one_tag_per_download() {
        let started = download_toast(BrowserDownloadId::from(9), "a.iso", &DownloadStage::Started);
        let finished = download_toast(
            BrowserDownloadId::from(9),
            "a.iso",
            &DownloadStage::Finished,
        );
        assert_eq!(started.tag, finished.tag);
    }
}
