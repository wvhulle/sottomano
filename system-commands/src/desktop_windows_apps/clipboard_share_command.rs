use std::{
    io,
    process::{ExitStatus, Stdio},
};

use tokio::{io::AsyncWriteExt, process::Command};

#[derive(Debug, thiserror::Error)]
pub enum ShareCommandError {
    #[error("the share command names no program")]
    NoProgram,
    #[error("cannot start {program}: {source}")]
    Spawn { program: String, source: io::Error },
    #[error("cannot pass the copied content to {program}: {source}")]
    ContentWrite { program: String, source: io::Error },
    #[error("cannot wait for {program}: {source}")]
    Wait { program: String, source: io::Error },
    #[error("{program} ended with {status}")]
    Unsuccessful { program: String, status: ExitStatus },
}

pub async fn share_copied_text(
    command: Vec<String>,
    copied_text: String,
) -> Result<(), ShareCommandError> {
    let Some((program, arguments)) = command.split_first() else {
        return Err(ShareCommandError::NoProgram);
    };
    let mut running = Command::new(program)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|source| ShareCommandError::Spawn {
            program: program.clone(),
            source,
        })?;
    let mut content_input = running
        .stdin
        .take()
        .expect("the share command was spawned with piped stdin");
    content_input
        .write_all(copied_text.as_bytes())
        .await
        .map_err(|source| ShareCommandError::ContentWrite {
            program: program.clone(),
            source,
        })?;
    drop(content_input);
    let status = running
        .wait()
        .await
        .map_err(|source| ShareCommandError::Wait {
            program: program.clone(),
            source,
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(ShareCommandError::Unsuccessful {
            program: program.clone(),
            status,
        })
    }
}
