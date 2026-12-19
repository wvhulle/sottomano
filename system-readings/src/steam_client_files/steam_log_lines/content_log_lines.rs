use std::time::Duration;

use winnow::{
    Parser, Result,
    ascii::{dec_uint, float, space0},
    combinator::{alt, delimited, opt, preceded, repeat, separated_pair, terminated},
    error::ContextError,
    token::{rest, take_till},
};

use super::{SteamAppId, app_id};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContentStateFlag {
    FullyInstalled,
    UpdateRequired,
    UpdateQueued,
    UpdateRunning,
    UpdateStarted,
    UpdateOptional,
    AppRunning,
    FilesCorrupt,
    OtherFlag(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateHold {
    Unheld,
    Suspended,
    DelayedFor(Duration),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateProgress {
    pub downloaded_bytes: u64,
    pub download_total_bytes: u64,
    pub staged_bytes: u64,
    pub stage_total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ContentLogLine {
    StateChanged {
        app_id: SteamAppId,
        flags: Vec<ContentStateFlag>,
        hold: UpdateHold,
    },
    UpdateStarted {
        app_id: SteamAppId,
        progress: UpdateProgress,
    },
    UpdateFinished {
        app_id: SteamAppId,
    },
    UpdateCanceled {
        app_id: SteamAppId,
    },
    DownloadRate {
        megabits_per_second: f64,
    },
    ClientStarted,
    Unrecognised,
}

fn state_flag(input: &mut &str) -> Result<ContentStateFlag> {
    terminated(take_till(1.., [',', '(']), ',')
        .map(|flag: &str| match flag.trim() {
            "Fully Installed" => ContentStateFlag::FullyInstalled,
            "Update Required" => ContentStateFlag::UpdateRequired,
            "Update Queued" => ContentStateFlag::UpdateQueued,
            "Update Running" => ContentStateFlag::UpdateRunning,
            "Update Started" => ContentStateFlag::UpdateStarted,
            "Update Optional" => ContentStateFlag::UpdateOptional,
            "App Running" => ContentStateFlag::AppRunning,
            "Files Corrupt" => ContentStateFlag::FilesCorrupt,
            other => ContentStateFlag::OtherFlag(other.to_owned()),
        })
        .parse_next(input)
}

fn update_hold(input: &mut &str) -> Result<UpdateHold> {
    preceded(
        space0,
        opt(alt((
            "(Suspended)".value(UpdateHold::Suspended),
            delimited("(Update delayed for ", dec_uint, " secs)")
                .map(|seconds| UpdateHold::DelayedFor(Duration::from_secs(seconds))),
        ))),
    )
    .map(|hold| hold.unwrap_or(UpdateHold::Unheld))
    .parse_next(input)
}

fn state_changed(input: &mut &str) -> Result<ContentLogLine> {
    (
        delimited("AppID ", app_id, " state changed : "),
        repeat(0.., state_flag),
        update_hold,
    )
        .map(|(app_id, flags, hold)| ContentLogLine::StateChanged {
            app_id,
            flags,
            hold,
        })
        .parse_next(input)
}

struct ByteFraction {
    done: u64,
    total: u64,
}

fn byte_fraction<'input>(
    label: &'static str,
) -> impl Parser<&'input str, ByteFraction, ContextError> {
    preceded((label, ' '), separated_pair(dec_uint, '/', dec_uint))
        .map(|(done, total)| ByteFraction { done, total })
}

fn update_started(input: &mut &str) -> Result<ContentLogLine> {
    (
        delimited("AppID ", app_id, " update started : "),
        terminated(byte_fraction("download"), ", "),
        terminated(byte_fraction("store"), ", "),
        terminated(byte_fraction("reuse"), ", "),
        terminated(byte_fraction("delta"), ", "),
        byte_fraction("stage"),
    )
        .map(
            |(
                app_id,
                ByteFraction {
                    done: downloaded_bytes,
                    total: download_total_bytes,
                },
                _,
                _,
                _,
                ByteFraction {
                    done: staged_bytes,
                    total: stage_total_bytes,
                },
            )| {
                ContentLogLine::UpdateStarted {
                    app_id,
                    progress: UpdateProgress {
                        downloaded_bytes,
                        download_total_bytes,
                        staged_bytes,
                        stage_total_bytes,
                    },
                }
            },
        )
        .parse_next(input)
}

fn update_finished(input: &mut &str) -> Result<ContentLogLine> {
    delimited("AppID ", app_id, " finished update")
        .map(|app_id| ContentLogLine::UpdateFinished { app_id })
        .parse_next(input)
}

fn update_canceled(input: &mut &str) -> Result<ContentLogLine> {
    delimited("AppID ", app_id, " update canceled")
        .map(|app_id| ContentLogLine::UpdateCanceled { app_id })
        .parse_next(input)
}

fn download_rate(input: &mut &str) -> Result<ContentLogLine> {
    delimited("Current download rate: ", float, " Mbps")
        .map(|megabits_per_second| ContentLogLine::DownloadRate {
            megabits_per_second,
        })
        .parse_next(input)
}

fn client_started(input: &mut &str) -> Result<ContentLogLine> {
    "Client version: "
        .value(ContentLogLine::ClientStarted)
        .parse_next(input)
}

impl From<&str> for ContentLogLine {
    fn from(mut message: &str) -> Self {
        let recognised = alt((
            state_changed,
            update_started,
            update_finished,
            update_canceled,
            download_rate,
            client_started,
            rest.value(ContentLogLine::Unrecognised),
        ))
        .parse_next(&mut message);
        match recognised {
            Ok(meaning) => meaning,
            Err(_) => ContentLogLine::Unrecognised,
        }
    }
}
