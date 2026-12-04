use std::num::NonZeroU32;

use super::{InhibitCallLedger, ScreenSaverBusEvent, StateChange};

const CALL_SERIAL: NonZeroU32 = NonZeroU32::MIN;

fn called(caller: &str) -> ScreenSaverBusEvent {
    ScreenSaverBusEvent::InhibitCalled {
        caller: caller.to_owned(),
        serial: CALL_SERIAL,
        stated_name: "Firefox".to_owned(),
        reason: "Playing video".to_owned(),
    }
}

fn returned(caller: &str, cookie: u32) -> ScreenSaverBusEvent {
    ScreenSaverBusEvent::CookieReturned {
        caller: caller.to_owned(),
        call_serial: CALL_SERIAL,
        cookie,
    }
}

#[test]
fn a_closed_connection_releases_everything_it_held() {
    let mut ledger = InhibitCallLedger::default();
    ledger.apply(called(":1.5"));
    ledger.apply(returned(":1.5", 7));
    ledger.apply(called(":1.5"));
    assert_eq!(
        ledger.apply(ScreenSaverBusEvent::ConnectionClosed {
            connection: ":1.5".to_owned(),
        }),
        StateChange::Changed
    );
    assert!(ledger.held.is_empty());
    assert!(ledger.awaiting_cookies.is_empty());
}
