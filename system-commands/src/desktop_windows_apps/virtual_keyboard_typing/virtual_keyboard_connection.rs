use std::{io::Write, os::fd::AsFd, time::Instant};

use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, delegate_noop,
    globals::{BindError, GlobalListContents, registry_queue_init},
    protocol::{
        wl_keyboard::{KeyState, KeymapFormat},
        wl_registry::{self, WlRegistry},
        wl_seat::WlSeat,
    },
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

use super::{
    VirtualKeyboardTypingError,
    typed_key_keymap::{TypedKeyBatch, typed_key_batches},
};

struct NoEventsExpected;

impl Dispatch<WlRegistry, GlobalListContents> for NoEventsExpected {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(NoEventsExpected: ignore WlSeat);
delegate_noop!(NoEventsExpected: ignore ZwpVirtualKeyboardManagerV1);
delegate_noop!(NoEventsExpected: ignore ZwpVirtualKeyboardV1);

pub(super) struct VirtualKeyboardConnection {
    event_queue: EventQueue<NoEventsExpected>,
    virtual_keyboard: ZwpVirtualKeyboardV1,
    connected_at: Instant,
}

impl VirtualKeyboardConnection {
    pub(super) fn connect() -> Result<Self, VirtualKeyboardTypingError> {
        let connection = Connection::connect_to_env()?;
        let (globals, event_queue) = registry_queue_init::<NoEventsExpected>(&connection)?;
        let queue_handle = event_queue.handle();
        let seat: WlSeat = match globals.bind(&queue_handle, 1..=1, ()) {
            Ok(seat) => seat,
            Err(BindError::NotPresent | BindError::UnsupportedVersion) => {
                return Err(VirtualKeyboardTypingError::NoSeat);
            }
        };
        let manager: ZwpVirtualKeyboardManagerV1 = match globals.bind(&queue_handle, 1..=1, ()) {
            Ok(manager) => manager,
            Err(BindError::NotPresent | BindError::UnsupportedVersion) => {
                return Err(VirtualKeyboardTypingError::ProtocolNotOffered);
            }
        };
        let virtual_keyboard = manager.create_virtual_keyboard(&seat, &queue_handle, ());
        Ok(Self {
            event_queue,
            virtual_keyboard,
            connected_at: Instant::now(),
        })
    }

    pub(super) fn type_text(mut self, text: &str) -> Result<(), VirtualKeyboardTypingError> {
        typed_key_batches(text)
            .iter()
            .try_for_each(|batch| self.type_key_batch(batch))
    }

    fn type_key_batch(&mut self, batch: &TypedKeyBatch) -> Result<(), VirtualKeyboardTypingError> {
        let mut keymap_bytes = batch.xkb_keymap_text().into_bytes();
        keymap_bytes.push(0);
        let keymap_size =
            u32::try_from(keymap_bytes.len()).expect("a typing keymap is far below 4 GiB");
        let mut keymap_file =
            tempfile::tempfile().map_err(VirtualKeyboardTypingError::KeymapNotWritten)?;
        keymap_file
            .write_all(&keymap_bytes)
            .map_err(VirtualKeyboardTypingError::KeymapNotWritten)?;
        self.virtual_keyboard.keymap(
            u32::from(KeymapFormat::XkbV1),
            keymap_file.as_fd(),
            keymap_size,
        );
        self.event_queue.roundtrip(&mut NoEventsExpected)?;
        batch.pressed_evdev_codes().try_for_each(|evdev_code| {
            self.send_key_state(evdev_code, KeyState::Pressed);
            self.send_key_state(evdev_code, KeyState::Released);
            self.event_queue.roundtrip(&mut NoEventsExpected)?;
            Ok(())
        })
    }

    fn send_key_state(&self, evdev_code: u32, key_state: KeyState) {
        let since_connecting = Instant::now()
            .checked_duration_since(self.connected_at)
            .expect("the connection was made before any key is sent");
        let elapsed_millis = u32::try_from(since_connecting.as_millis())
            .expect("typing one text finishes within 49 days");
        self.virtual_keyboard
            .key(elapsed_millis, evdev_code, u32::from(key_state));
    }
}
