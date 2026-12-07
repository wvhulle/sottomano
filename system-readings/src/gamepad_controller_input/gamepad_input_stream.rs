use std::time::Instant;

use futures::{Stream, StreamExt, stream, stream::BoxStream};
use sottomano_toml_config::panel_menus::gaming_menu::gamepad_bindings::VirtualPointerNeed;
use tokio::time::timeout_at;

use super::{
    evdev_gamepad_devices::{RawGamepadEvent, gamepad_node_discovery::raw_gamepad_events},
    gamepad_input_machine::{
        GamepadInput, GamepadMachine, GamepadStreamSettings, MachineEffect, MachineInput,
    },
    wlr_virtual_pointer_motion::VirtualPointer,
};

struct GamepadDriver {
    machine: GamepadMachine,
    raw: BoxStream<'static, RawGamepadEvent>,
    pointer: PointerConnection,
}

enum PointerConnection {
    Connected(Box<VirtualPointer>),
    Unavailable,
}

impl GamepadDriver {
    async fn next_input(&mut self) -> Option<MachineInput> {
        let Some(deadline) = self.machine.next_deadline() else {
            return self.raw.next().await.map(MachineInput::Raw);
        };
        match timeout_at(deadline.into(), self.raw.next()).await {
            Ok(raw) => raw.map(MachineInput::Raw),
            Err(_) => Some(MachineInput::Tick),
        }
    }

    async fn apply(&mut self, effects: Vec<MachineEffect>) -> Vec<GamepadInput> {
        let mut delivered = Vec::new();
        for effect in effects {
            match effect {
                MachineEffect::Deliver(input) => delivered.push(input),
                MachineEffect::Pointer(effect) => {
                    if let PointerConnection::Connected(pointer) = &mut self.pointer
                        && let Err(pointer_failure) = pointer.apply(effect).await
                    {
                        tracing::warn!("gamepad: pointer steering stopped: {pointer_failure}");
                        self.pointer = PointerConnection::Unavailable;
                    }
                }
            }
        }
        delivered
    }
}

async fn connected_pointer(settings: &GamepadStreamSettings) -> PointerConnection {
    if settings.steering.virtual_pointer_need() == VirtualPointerNeed::Unneeded {
        return PointerConnection::Unavailable;
    }
    match VirtualPointer::connect().await {
        Ok(pointer) => PointerConnection::Connected(Box::new(pointer)),
        Err(error) => {
            tracing::warn!("gamepad: pointer steering unavailable: {error}");
            PointerConnection::Unavailable
        }
    }
}

fn driven_inputs(driver: GamepadDriver) -> impl Stream<Item = GamepadInput> + Send {
    stream::unfold(driver, |mut driver| async move {
        let input = driver.next_input().await?;
        let effects = driver.machine.step(input, Instant::now());
        let delivered = driver.apply(effects).await;
        Some((stream::iter(delivered), driver))
    })
    .flatten()
}

pub fn gamepad_inputs(settings: GamepadStreamSettings) -> impl Stream<Item = GamepadInput> + Send {
    stream::once(async move {
        let alias_bus = settings.alias_bus.clone();
        let pointer = connected_pointer(&settings).await;
        GamepadDriver {
            machine: GamepadMachine::new(settings),
            raw: raw_gamepad_events(alias_bus).boxed(),
            pointer,
        }
    })
    .flat_map(driven_inputs)
}
