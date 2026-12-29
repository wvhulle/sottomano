use std::io;

use zbus::{Connection, fdo};

use crate::bus_contract::ControlCallRefusal;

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

pub enum PanelDelivery<Reply> {
    Delivered(Reply),
    PanelAbsent,
}

pub fn panel_delivery<Reply>(
    call: Result<Reply, ControlCallRefusal>,
) -> Result<PanelDelivery<Reply>, ControlCallRefusal> {
    match call {
        Err(ControlCallRefusal::ZBus(zbus::Error::FDO(standard_error)))
            if matches!(*standard_error, fdo::Error::ServiceUnknown(_)) =>
        {
            Ok(PanelDelivery::PanelAbsent)
        }
        call => call.map(PanelDelivery::Delivered),
    }
}
