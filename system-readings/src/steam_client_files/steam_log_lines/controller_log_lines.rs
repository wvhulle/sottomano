use std::path::PathBuf;

use winnow::{
    Parser, Result,
    ascii::{dec_int, dec_uint, hex_uint, space0, space1},
    combinator::{alt, delimited, preceded, separated_pair, terminated},
    token::{rest, take_till},
};

use super::LogLineShape;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerConnectionState {
    WirelessEstablished,
    Disconnected,
    OtherState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadioSignalSample {
    pub rssi_dbm: i16,
    pub channel: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControllerLogLine {
    LocalDeviceFound,
    DeviceUsbIds {
        vendor: u16,
        product: u16,
    },
    DevicePath(PathBuf),
    DeviceOpened {
        device_index: u8,
    },
    ConnectionStateChanged {
        device_index: u8,
        state: ControllerConnectionState,
    },
    XInputSlotReserved {
        slot: u8,
    },
    RadioSignal(RadioSignalSample),
    Unrecognised,
}

fn local_device_found(input: &mut &str) -> Result<ControllerLogLine> {
    "Local Device Found"
        .value(ControllerLogLine::LocalDeviceFound)
        .parse_next(input)
}

fn device_usb_ids(input: &mut &str) -> Result<ControllerLogLine> {
    preceded(
        ("type:", space1),
        separated_pair(hex_uint, space1, hex_uint),
    )
    .map(|(vendor, product)| ControllerLogLine::DeviceUsbIds { vendor, product })
    .parse_next(input)
}

fn device_path(input: &mut &str) -> Result<ControllerLogLine> {
    preceded(("path:", space1), take_till(1.., char::is_whitespace))
        .map(|path: &str| ControllerLogLine::DevicePath(PathBuf::from(path)))
        .parse_next(input)
}

fn device_opened(input: &mut &str) -> Result<ControllerLogLine> {
    delimited(
        "!! Steam controller device opened for index ",
        dec_uint,
        '.',
    )
    .map(|device_index| ControllerLogLine::DeviceOpened { device_index })
    .parse_next(input)
}

fn connection_state(input: &mut &str) -> Result<ControllerConnectionState> {
    take_till(1.., char::is_whitespace)
        .map(|state: &str| match state {
            "wireless_established" => ControllerConnectionState::WirelessEstablished,
            "disconnected" => ControllerConnectionState::Disconnected,
            _ => ControllerConnectionState::OtherState,
        })
        .parse_next(input)
}

fn connection_state_changed(input: &mut &str) -> Result<ControllerLogLine> {
    (
        preceded("SetLocalControllerConnectionState for ", dec_uint),
        preceded(" to ", connection_state),
    )
        .map(
            |(device_index, state)| ControllerLogLine::ConnectionStateChanged {
                device_index,
                state,
            },
        )
        .parse_next(input)
}

fn xinput_slot_reserved(input: &mut &str) -> Result<ControllerLogLine> {
    preceded("Steam Controller reserving XInput slot ", dec_uint)
        .map(|slot| ControllerLogLine::XInputSlotReserved { slot })
        .parse_next(input)
}

fn radio_signal(input: &mut &str) -> Result<ControllerLogLine> {
    (
        terminated(dec_uint::<_, u32, _>, (" pkts", space1)),
        terminated(dec_uint::<_, u32, _>, ('+', space0)),
        terminated(dec_uint::<_, u32, _>, (" int ", dec_uint::<_, u32, _>)),
        delimited(" RSSI ", dec_int, "dBm"),
        preceded((" chan", space1), dec_uint),
    )
        .map(|(_, _, _, rssi_dbm, channel)| {
            ControllerLogLine::RadioSignal(RadioSignalSample { rssi_dbm, channel })
        })
        .parse_next(input)
}

impl From<LogLineShape<'_>> for ControllerLogLine {
    fn from(shape: LogLineShape<'_>) -> Self {
        let mut message = match shape {
            LogLineShape::Stamped { message, .. } => message,
            LogLineShape::Continuation(line) => line.trim_start(),
        };
        let recognised = alt((
            local_device_found,
            device_usb_ids,
            device_path,
            device_opened,
            connection_state_changed,
            xinput_slot_reserved,
            radio_signal,
            rest.value(ControllerLogLine::Unrecognised),
        ))
        .parse_next(&mut message);
        match recognised {
            Ok(meaning) => meaning,
            Err(_) => ControllerLogLine::Unrecognised,
        }
    }
}
