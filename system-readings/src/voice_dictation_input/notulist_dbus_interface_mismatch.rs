use futures::{StreamExt, stream::FusedStream};
use notulist_dictation_proxy::{DICTATION_INTERFACE, DictationInterfaceOffer};

use crate::{
    PushedSource, Source,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
    voice_dictation_input::{NotulistInterfaces, notulist_interface_offers},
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
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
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
}
