use sottomano_system_readings::{
    media_playback_audio::mpris_players::{
        Command, MediaPlayer2Proxy, PlayerProxy, QueueOrder, micros,
    },
    system_protocol_clients::dbus_desktop_buses::SessionBus,
};
use zbus::proxy::CacheProperties;

use crate::sink_write_errors::BusWriteError;

pub async fn control(
    session_bus: SessionBus,
    bus: String,
    command: Command,
) -> Result<(), BusWriteError> {
    let session = session_bus.connection;
    let player = || async {
        PlayerProxy::builder(&session)
            .destination(bus.clone())
            .cache_properties(CacheProperties::No)
            .build()
            .await
    };
    let root = || async {
        MediaPlayer2Proxy::builder(&session)
            .destination(bus.clone())
            .cache_properties(CacheProperties::No)
            .build()
            .await
    };
    let commanded = match command {
        Command::Play => player().await?.play().await,
        Command::Pause => player().await?.pause().await,
        Command::Stop => player().await?.stop().await,
        Command::Next => player().await?.next().await,
        Command::Previous => player().await?.previous().await,
        Command::SetPosition(track, position) => {
            player().await?.set_position(&track, micros(position)).await
        }
        Command::Seek(offset) => player().await?.seek(offset).await,
        Command::SetQueueOrder(queue_order) => {
            player()
                .await?
                .set_shuffle(queue_order == QueueOrder::Shuffled)
                .await
        }
        Command::SetLoopMode(mode) => player().await?.set_loop_status(&mode.to_string()).await,
        Command::Raise => root().await?.raise().await,
        Command::Quit => root().await?.quit().await,
    };
    Ok(commanded?)
}
