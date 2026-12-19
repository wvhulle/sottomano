use std::{
    io::{self, ErrorKind},
    os::unix::process::parent_id,
    pin::pin,
};

use futures::StreamExt;
use sottomano_ctl::{
    browser_page_reports::{
        BrowserDownloadId, BrowserPageReportsProxy, BrowserProcessId, DownloadStage,
        ExtensionFrame, HostFrame, TabMuteRequestedStream,
    },
    window_notifications::{
        BodyFormat, FocusedWindowPolicy, NotificationSeverity, NotifyRequest, SenderBinding,
        ToastCategory, ToastProgress, ToastReply, ToastSound, ToastTag, ToastWindowTarget,
        WindowNotification, WindowNotificationsProxy,
    },
};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, stdin, stdout};
use zbus::{Connection, proxy::CacheProperties};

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
    }
}

async fn deliver_extension_frame(
    frame: ExtensionFrame,
    page_reports: &BrowserPageReportsProxy<'_>,
    notifications: &WindowNotificationsProxy<'_>,
) -> zbus::Result<()> {
    match frame {
        ExtensionFrame::OpenPages { pages } => page_reports.report_open_pages(&pages).await,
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
    page_reports: &BrowserPageReportsProxy<'_>,
    notifications: &WindowNotificationsProxy<'_>,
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

async fn relay_mute_requests(
    mute_requests: TabMuteRequestedStream,
    browser_pid: BrowserProcessId,
) -> Result<(), BrowserHostFailure> {
    let mut output = stdout();
    let mut mute_requests = pin!(mute_requests);
    while let Some(mute_request) = mute_requests.next().await {
        let arguments = mute_request.args()?;
        if arguments.browser_pid != browser_pid {
            continue;
        }
        write_host_frame(
            &mut output,
            &HostFrame::SetTabMuted {
                tab_id: arguments.tab_id,
                muting: arguments.muting,
            },
        )
        .await?;
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), BrowserHostFailure> {
    let connection = Connection::session().await?;
    let page_reports = BrowserPageReportsProxy::builder(&connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let notifications = WindowNotificationsProxy::builder(&connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let browser_pid = BrowserProcessId(parent_id().cast_signed());
    let mute_requests = page_reports.receive_tab_mute_requested().await?;
    tokio::select! {
        forwarded = forward_extension_frames(&page_reports, &notifications) => forwarded,
        relayed = relay_mute_requests(mute_requests, browser_pid) => relayed,
    }
}

#[cfg(test)]
mod tests {
    use bytesize::ByteSize;
    use sottomano_ctl::browser_page_reports::{
        BrowserTabId, BrowserWindowId, BrowsingPrivacy, DownloadCount, OpenBrowserPage, PageLoad,
        ReportedCaptures, ReportedDownloads, TabMuting, TabSound,
    };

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
    async fn open_pages_frame_decodes_into_pages() {
        let json_text = r#"{"kind":"open-pages","pages":[{"tab_id":7,"window_id":3,"window_title":"Issues","host":"github.com","url":"https://github.com/issues","favicon_url":"","sound":"audible","container_name":"Work","privacy":"regular","captures":{"camera":true,"microphone":false,"screen":false},"load":"loading","downloads":{"active":1,"received":5,"total":10}}]}"#;
        let frame_bytes = framed(json_text);
        let ExtensionInput::Frame(frame) = read_extension_input(&mut frame_bytes.as_slice())
            .await
            .unwrap()
        else {
            panic!("expected a frame");
        };
        assert_eq!(
            frame,
            ExtensionFrame::OpenPages {
                pages: vec![OpenBrowserPage {
                    tab_id: BrowserTabId(7),
                    window_id: BrowserWindowId(3),
                    window_title: "Issues".to_owned(),
                    host: "github.com".to_owned(),
                    url: "https://github.com/issues".to_owned(),
                    sound: TabSound::Audible,
                    container_name: "Work".to_owned(),
                    captures: ReportedCaptures {
                        camera: true,
                        ..ReportedCaptures::default()
                    },
                    load: PageLoad::Loading,
                    downloads: ReportedDownloads {
                        active: DownloadCount(1),
                        received: ByteSize::b(5),
                        total: ByteSize::b(10),
                    },
                    favicon_url: String::new(),
                    privacy: BrowsingPrivacy::Regular,
                }],
            }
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
                download_id: BrowserDownloadId(3),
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
            &HostFrame::SetTabMuted {
                tab_id: BrowserTabId(4),
                muting: TabMuting::Mute,
            },
        )
        .await
        .unwrap();
        assert_eq!(
            written,
            framed(r#"{"kind":"set-tab-muted","tab_id":4,"muting":"mute"}"#)
        );
    }

    #[tokio::test]
    async fn page_from_an_older_extension_decodes_with_defaults() {
        let json_text = r#"{"kind":"open-pages","pages":[{"tab_id":7,"window_title":"Issues","host":"github.com","favicon_url":"","sound":"silent","container_name":"","privacy":"private"}]}"#;
        let frame_bytes = framed(json_text);
        let ExtensionInput::Frame(ExtensionFrame::OpenPages { pages }) =
            read_extension_input(&mut frame_bytes.as_slice())
                .await
                .unwrap()
        else {
            panic!("expected an open-pages frame");
        };
        assert_eq!(pages[0].load, PageLoad::Loaded);
        assert_eq!(pages[0].downloads, ReportedDownloads::default());
        assert_eq!(pages[0].window_id, BrowserWindowId::WINDOW_ID_NONE);
    }

    #[test]
    fn download_toasts_share_one_tag_per_download() {
        let started = download_toast(BrowserDownloadId(9), "a.iso", &DownloadStage::Started);
        let finished = download_toast(BrowserDownloadId(9), "a.iso", &DownloadStage::Finished);
        assert_eq!(started.tag, finished.tag);
    }
}
