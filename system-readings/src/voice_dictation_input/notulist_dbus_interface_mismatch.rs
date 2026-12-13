use futures::{Stream, StreamExt};

use crate::{
    PushedSource, Source,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, InterfaceOffer, SessionBus},
    voice_dictation_input::notulist_interface_offers,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotulistInterfaceMismatch {
    pub expected_interface: String,
    pub offered_versions: Vec<String>,
}

impl Source for NotulistInterfaceMismatch {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Interface mismatch";
}

impl PushedSource for NotulistInterfaceMismatch {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        notulist_interface_offers(session_bus.connection).map(|offer| match offer {
            Some(Ok(InterfaceOffer::OtherVersionsOffered {
                expected_interface,
                offered_versions,
            })) => Ok(NotulistInterfaceMismatch {
                expected_interface,
                offered_versions,
            }),
            Some(Ok(InterfaceOffer::ExpectedInterfaceOffered) | Err(_)) | None => {
                Err(BusReadError::Absent)
            }
        })
    }
}
