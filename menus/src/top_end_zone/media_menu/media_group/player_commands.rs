use iced::Task;
use sottomano_system_commands::{
    media_playback_audio::mpris_player_commands, sink_write_errors::BusWriteError,
};
use sottomano_system_readings::media_playback_audio::mpris_players::{
    Command, CommandOffer, Media,
};

use super::player_group::PlayerMessage;

pub(super) fn raise_by_mpris(media: &Media) -> Task<PlayerMessage> {
    match media.capabilities.raise {
        CommandOffer::Offered => send(&media.bus, Command::Raise),
        CommandOffer::NotOffered => Task::none(),
    }
}

pub(super) fn send(bus: &str, command: Command) -> Task<PlayerMessage> {
    Task::future(mpris_player_commands::control(bus.to_owned(), command)).then(|dispatched| {
        match dispatched {
            Ok(()) => Task::none(),
            Err(bus_failure) => Task::done(PlayerMessage::CommandRefused(
                command_refusal(bus_failure).into(),
            )),
        }
    })
}

fn command_refusal(bus_failure: BusWriteError) -> zbus::Error {
    match bus_failure {
        BusWriteError::Call(call_failure) => call_failure,
        BusWriteError::ServiceUnreachable(_) | BusWriteError::Refused => {
            zbus::Error::Failure(bus_failure.to_string())
        }
    }
}
