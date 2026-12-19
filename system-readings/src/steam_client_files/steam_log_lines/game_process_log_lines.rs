use sottomano_ctl::system_ids::ProcessId;
use winnow::{
    Parser, Result,
    ascii::dec_uint,
    combinator::{alt, delimited, preceded, separated_pair},
    token::rest,
};

use super::{SteamAppId, app_id};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameProcessLogLine {
    TrackingStarted {
        app_id: SteamAppId,
        process_id: ProcessId,
    },
    TrackingStopped {
        app_id: SteamAppId,
        process_id: ProcessId,
    },
    RemovedFromRunning {
        app_id: SteamAppId,
    },
    ClientStarted,
    Unrecognised,
}

fn tracking_started(input: &mut &str) -> Result<GameProcessLogLine> {
    (
        delimited("AppID ", app_id, " adding PID "),
        dec_uint.try_map(|raw_pid: u32| ProcessId::try_from(raw_pid)),
        " as a tracked process",
    )
        .map(|(app_id, process_id, _)| GameProcessLogLine::TrackingStarted { app_id, process_id })
        .parse_next(input)
}

fn tracking_stopped(input: &mut &str) -> Result<GameProcessLogLine> {
    separated_pair(
        preceded("AppID ", app_id),
        " no longer tracking PID ",
        dec_uint.try_map(|raw_pid: u32| ProcessId::try_from(raw_pid)),
    )
    .map(|(app_id, process_id)| GameProcessLogLine::TrackingStopped { app_id, process_id })
    .parse_next(input)
}

fn removed_from_running(input: &mut &str) -> Result<GameProcessLogLine> {
    delimited("Remove ", app_id, " from running list")
        .map(|app_id| GameProcessLogLine::RemovedFromRunning { app_id })
        .parse_next(input)
}

fn client_started(input: &mut &str) -> Result<GameProcessLogLine> {
    "Client version: "
        .value(GameProcessLogLine::ClientStarted)
        .parse_next(input)
}

impl From<&str> for GameProcessLogLine {
    fn from(mut message: &str) -> Self {
        let recognised = alt((
            tracking_started,
            tracking_stopped,
            removed_from_running,
            client_started,
            rest.value(GameProcessLogLine::Unrecognised),
        ))
        .parse_next(&mut message);
        match recognised {
            Ok(meaning) => meaning,
            Err(_) => GameProcessLogLine::Unrecognised,
        }
    }
}
