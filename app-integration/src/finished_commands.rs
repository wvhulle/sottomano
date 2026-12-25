use std::{
    ffi::OsStr,
    io::{self, ErrorKind},
    os::unix::ffi::OsStrExt,
    process::Output,
};

const SHOWN_STDERR_CHARACTERS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("{program} is not installed")]
    NotInstalled { program: String },
    #[error("cannot run {program}: {detail}")]
    Spawn { program: String, detail: String },
    #[error("{program} printed output that is not utf-8: {detail}")]
    NotUtf8 { program: String, detail: String },
    #[error("{program} failed: {stderr}")]
    Failed { program: String, stderr: String },
}

pub fn successful_stdout(program: &str, finished: io::Result<Output>) -> Result<String, Error> {
    let output = finished.map_err(|spawn_failure| match spawn_failure.kind() {
        ErrorKind::NotFound => Error::NotInstalled {
            program: program.to_owned(),
        },
        _ => Error::Spawn {
            program: program.to_owned(),
            detail: spawn_failure.to_string(),
        },
    })?;
    if !output.status.success() {
        return Err(Error::Failed {
            program: program.to_owned(),
            stderr: OsStr::from_bytes(&output.stderr)
                .display()
                .to_string()
                .trim()
                .chars()
                .take(SHOWN_STDERR_CHARACTERS)
                .collect(),
        });
    }
    String::from_utf8(output.stdout).map_err(|non_utf8_output| Error::NotUtf8 {
        program: program.to_owned(),
        detail: non_utf8_output.utf8_error().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use std::{
        io::{self, ErrorKind},
        os::unix::process::ExitStatusExt,
        process::{ExitStatus, Output},
    };

    use super::{Error, successful_stdout};

    const EXIT_FAILURE_WAIT_STATUS: i32 = 1 << 8;

    fn finished_output(wait_status: i32) -> Output {
        Output {
            status: ExitStatus::from_raw(wait_status),
            stdout: b"listing\n".to_vec(),
            stderr: b"no access\n".to_vec(),
        }
    }

    #[test]
    fn a_successful_command_yields_its_output() {
        assert_eq!(
            successful_stdout("wg", Ok(finished_output(0))),
            Ok("listing\n".to_owned())
        );
    }

    #[test]
    fn a_failed_command_yields_its_trimmed_stderr() {
        assert_eq!(
            successful_stdout("wg", Ok(finished_output(EXIT_FAILURE_WAIT_STATUS))),
            Err(Error::Failed {
                program: "wg".to_owned(),
                stderr: "no access".to_owned(),
            })
        );
    }

    #[test]
    fn an_absent_program_is_not_installed() {
        assert_eq!(
            successful_stdout("wg", Err(io::Error::from(ErrorKind::NotFound))),
            Err(Error::NotInstalled {
                program: "wg".to_owned(),
            })
        );
    }
}
