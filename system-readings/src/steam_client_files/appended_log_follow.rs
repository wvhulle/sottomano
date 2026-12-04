use std::{
    fs::File,
    future::ready,
    io::{self, Read, Seek, SeekFrom},
    mem,
    path::PathBuf,
    time::Duration,
};

use futures::Stream;

use crate::{
    delivery_cadence_drivers::{
        CarriedRead, ChangeTriggerStreams, ChangeWatchFailure, RereadSchedule,
    },
    system_protocol_clients::inotify_directory_changes::{self, WatchTarget},
};

const MINIMUM_REREAD_GAP: Duration = Duration::from_millis(250);

#[derive(Debug)]
struct AppendedLogFollow {
    log_path: PathBuf,
    read_offset: u64,
    unfinished_bytes: Vec<u8>,
}

impl AppendedLogFollow {
    fn appended_lines(&mut self) -> io::Result<Vec<String>> {
        let mut log_file = match File::open(&self.log_path) {
            Ok(log_file) => log_file,
            Err(open_failure) if open_failure.kind() == io::ErrorKind::NotFound => {
                self.read_offset = 0;
                self.unfinished_bytes.clear();
                return Ok(Vec::new());
            }
            Err(open_failure) => return Err(open_failure),
        };
        let current_length = log_file.metadata()?.len();
        if current_length < self.read_offset {
            self.read_offset = 0;
            self.unfinished_bytes.clear();
        }
        log_file.seek(SeekFrom::Start(self.read_offset))?;
        let appended_length = log_file.read_to_end(&mut self.unfinished_bytes)?;
        self.read_offset += appended_length as u64;
        let Some(last_newline) = self
            .unfinished_bytes
            .iter()
            .rposition(|byte| *byte == b'\n')
        else {
            return Ok(Vec::new());
        };
        let carried_tail = self.unfinished_bytes.split_off(last_newline + 1);
        let finished_bytes = mem::replace(&mut self.unfinished_bytes, carried_tail);
        Ok(finished_bytes
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .filter_map(|line| {
                str::from_utf8(line)
                    .inspect_err(|decode_failure| {
                        tracing::debug!(
                            "steam log {}: skipped a line that is not UTF-8: {decode_failure}",
                            self.log_path.display()
                        );
                    })
                    .ok()
            })
            .map(|line| line.trim_end_matches('\r').to_owned())
            .collect())
    }
}

pub fn appended_log_lines(
    log_path: PathBuf,
) -> impl Stream<Item = Result<Vec<String>, ChangeWatchFailure>> + Send {
    let follow = AppendedLogFollow {
        log_path: log_path.clone(),
        read_offset: 0,
        unfinished_bytes: Vec::new(),
    };
    inotify_directory_changes::changes(vec![WatchTarget::File(log_path)]).paced_rereads_carrying(
        MINIMUM_REREAD_GAP,
        follow,
        |mut follow| {
            let snapshot_fetch = follow
                .appended_lines()
                .map_err(ChangeWatchFailure::FileWatch);
            ready(CarriedRead {
                carried_state: follow,
                snapshot_fetch,
            })
        },
        |_| RereadSchedule::WaitForTrigger,
    )
}
