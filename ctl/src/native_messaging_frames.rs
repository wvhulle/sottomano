use std::io::{self, ErrorKind};

use sottomano_bus_contract::browser_page_reports::{ExtensionFrame, HostFrame};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

#[derive(Debug, thiserror::Error)]
pub enum BrowserHostFailure {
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

pub enum ExtensionInput {
    Frame(ExtensionFrame),
    Undecodable(serde_json::Error),
    Closed,
}

pub async fn read_extension_input(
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
    Ok(match serde_json::from_slice(&frame_bytes) {
        Ok(frame) => ExtensionInput::Frame(frame),
        Err(decoding_failure) => ExtensionInput::Undecodable(decoding_failure),
    })
}

pub async fn write_host_frame(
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

#[cfg(test)]
pub fn framed(json_text: &str) -> Vec<u8> {
    let mut frame_bytes = u32::try_from(json_text.len())
        .unwrap()
        .to_le_bytes()
        .to_vec();
    frame_bytes.extend_from_slice(json_text.as_bytes());
    frame_bytes
}

#[cfg(test)]
mod tests {
    use bytesize::ByteSize;
    use sottomano_bus_contract::browser_page_reports::{
        BrowserDownloadId, BrowserTabId, BrowserWindowId, DownloadCommand, DownloadOrigin,
        DownloadStage, DownloadedFile, ExtensionVersion, NewTabPlacement, NewWindowContext,
        NewWindowPage, ShellVersionAnswer, TabCommand,
    };

    use super::*;

    #[tokio::test]
    async fn an_unknown_frame_kind_leaves_the_next_frame_readable() {
        let mut frame_bytes = framed(r#"{"kind":"from-a-newer-extension"}"#);
        frame_bytes.extend(framed(
            r#"{"kind":"open-pages","extension_version":"0.3.0","pages":[]}"#,
        ));
        let mut input = frame_bytes.as_slice();
        assert!(matches!(
            read_extension_input(&mut input).await.unwrap(),
            ExtensionInput::Undecodable(_)
        ));
        let ExtensionInput::Frame(ExtensionFrame::OpenPages {
            extension_version, ..
        }) = read_extension_input(&mut input).await.unwrap()
        else {
            panic!("expected an open-pages frame");
        };
        assert_eq!(
            extension_version,
            ExtensionVersion::Reported("0.3.0".to_owned())
        );
    }

    #[tokio::test]
    async fn component_versions_frame_names_the_shell_answer() {
        let mut written = Vec::new();
        write_host_frame(
            &mut written,
            &HostFrame::ComponentVersions {
                host_version: "0.3.0".to_owned(),
                shell: ShellVersionAnswer::Answered {
                    version: "0.3.0".to_owned(),
                },
            },
        )
        .await
        .unwrap();
        assert_eq!(
            written,
            framed(
                r#"{"kind":"component-versions","host_version":"0.3.0","shell":{"state":"answered","version":"0.3.0"}}"#
            )
        );
    }

    #[tokio::test]
    async fn open_pages_frame_forwards_its_tabs_unparsed() {
        let json_text = r#"{"kind":"open-pages","pages":[{"tab_id":7,"window_title":"Issues"}]}"#;
        let frame_bytes = framed(json_text);
        let ExtensionInput::Frame(ExtensionFrame::OpenPages {
            extension_version,
            pages,
        }) = read_extension_input(&mut frame_bytes.as_slice())
            .await
            .unwrap()
        else {
            panic!("expected an open-pages frame");
        };
        assert_eq!(extension_version, ExtensionVersion::Unreported);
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
                file: DownloadedFile::Unlocated,
                origin: DownloadOrigin::Unreported,
                stage: DownloadStage::Failed {
                    failure_reason: "NETWORK_FAILED".to_owned(),
                },
            }
        );
    }

    #[tokio::test]
    async fn running_download_frame_names_its_window_and_bytes() {
        let json_text = r#"{"kind":"download","download_id":3,"file_name":"a.iso","file_path":"/tmp/a.iso","origin":{"source":"window","window_id":17},"stage":{"running":{"received":250,"total":1000}}}"#;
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
                file: DownloadedFile::Saved("/tmp/a.iso".into()),
                origin: DownloadOrigin::Window {
                    window_id: BrowserWindowId::from(17),
                },
                stage: DownloadStage::Running {
                    received: ByteSize::b(250),
                    total: ByteSize::b(1000),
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

    #[tokio::test]
    async fn open_window_frame_names_its_origin_tab_and_address() {
        let mut written = Vec::new();
        write_host_frame(
            &mut written,
            &HostFrame::OpenWindow {
                context: NewWindowContext::LikeTab {
                    tab_id: BrowserTabId::from(7),
                },
                page: NewWindowPage::Address {
                    url: "https://example.org/".to_owned(),
                },
            },
        )
        .await
        .unwrap();
        assert_eq!(
            written,
            framed(
                r#"{"kind":"open-window","context":{"origin":"like-tab","tab_id":7},"page":{"content":"address","url":"https://example.org/"}}"#
            )
        );
    }

    #[tokio::test]
    async fn reopen_and_download_command_frames_are_kebab_case() {
        let mut written = Vec::new();
        write_host_frame(&mut written, &HostFrame::ReopenWindow)
            .await
            .unwrap();
        write_host_frame(
            &mut written,
            &HostFrame::DownloadCommand {
                download_id: BrowserDownloadId::from(3),
                command: DownloadCommand::ShowInFolder,
            },
        )
        .await
        .unwrap();
        let mut expected = framed(r#"{"kind":"reopen-window"}"#);
        expected.extend(framed(
            r#"{"kind":"download-command","download_id":3,"command":"show-in-folder"}"#,
        ));
        assert_eq!(written, expected);
    }
}
