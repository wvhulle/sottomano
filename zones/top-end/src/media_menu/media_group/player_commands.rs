use iced::Task;
use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_system_commands::{
    media_playback_audio::mpris_player_commands, sink_write_errors::BusWriteError,
};
use sottomano_system_readings::{
    media_playback_audio::mpris_players::{Command, CommandOffer, Media},
    system_protocol_clients::dbus_desktop_buses::SessionBus,
};

use super::player_group::PlayerMessage;

pub(super) fn raise_by_mpris(
    session_bus: &BusLink<SessionBus>,
    media: &Media,
) -> Task<PlayerMessage> {
    match media.capabilities.raise {
        CommandOffer::Offered => send(session_bus, &media.bus, Command::Raise),
        CommandOffer::NotOffered => Task::none(),
    }
}

pub(super) fn send(
    session_bus: &BusLink<SessionBus>,
    bus: &str,
    command: Command,
) -> Task<PlayerMessage> {
    let BusLink::Connected(session_bus) = session_bus else {
        return Task::none();
    };
    Task::future(mpris_player_commands::control(
        session_bus.clone(),
        bus.to_owned(),
        command,
    ))
    .then(|dispatched| match dispatched {
        Ok(()) => Task::none(),
        Err(bus_failure) => Task::done(PlayerMessage::CommandRefused(command_refusal(bus_failure))),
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
