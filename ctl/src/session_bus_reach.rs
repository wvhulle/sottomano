use std::io;

use zbus::Connection;

pub enum SessionBusReach {
    Reached(Connection),
    Absent,
}

pub async fn reach_session_bus() -> zbus::Result<SessionBusReach> {
    match Connection::session().await {
        Ok(connection) => Ok(SessionBusReach::Reached(connection)),
        Err(zbus::Error::Address(_)) => Ok(SessionBusReach::Absent),
        Err(zbus::Error::InputOutput(io_error))
            if matches!(
                io_error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            Ok(SessionBusReach::Absent)
        }
        Err(other_error) => Err(other_error),
    }
}

const SERVICE_UNKNOWN: &str = "org.freedesktop.DBus.Error.ServiceUnknown";

pub enum PanelDelivery<Reply> {
    Delivered(Reply),
    PanelAbsent,
}

pub fn panel_delivery<Reply>(call: zbus::Result<Reply>) -> zbus::Result<PanelDelivery<Reply>> {
    match call {
        Err(zbus::Error::MethodError(error_name, _, _))
            if error_name.as_str() == SERVICE_UNKNOWN =>
        {
            Ok(PanelDelivery::PanelAbsent)
        }
        call => call.map(PanelDelivery::Delivered),
    }
}
