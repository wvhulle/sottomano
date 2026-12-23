use futures::{Stream, StreamExt};
use notulist_dictation_proxy::{DICTATION_INTERFACE, DictationInterfaceOffer};

use crate::{
    ReadCadence, Source,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
    voice_dictation_input::{NotulistInterfaces, notulist_interface_offers},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotulistInterfaceMismatch {
    pub expected_interface: String,
    pub offered_versions: Vec<String>,
}

#[derive(Debug, Clone, Hash)]
pub struct NotulistInterfaceMismatchSource {
    pub session_bus: SessionBus,
}

impl Source for NotulistInterfaceMismatchSource {
    type Value = NotulistInterfaceMismatch;
    type SourceError = BusReadError;

    const NAME: &'static str = "Interface mismatch";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<NotulistInterfaceMismatch, Self::SourceError>> + Send + 'static
    {
        let session_bus = self.session_bus;
        notulist_interface_offers(session_bus.connection)
            .map(|offer| match offer {
                NotulistInterfaces::Offered(DictationInterfaceOffer::OtherVersionsOffered {
                    offered_versions,
                }) => Ok(NotulistInterfaceMismatch {
                    expected_interface: DICTATION_INTERFACE.to_owned(),
                    offered_versions,
                }),
                NotulistInterfaces::Offered(DictationInterfaceOffer::ExpectedVersionOffered)
                | NotulistInterfaces::Unreadable
                | NotulistInterfaces::NotRunning => Err(BusReadError::Absent),
            })
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
