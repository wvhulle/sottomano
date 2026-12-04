use uom::si::ratio::percent;

use super::*;

fn at_micros(micros: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_micros(micros)
}

fn stamped_report(arrived_micros: u64, device_micros: u32) -> MotionReport {
    MotionReport {
        arrived_at: at_micros(arrived_micros),
        stamp: DeviceStamp::Micros(device_micros),
    }
}

fn opened_window() -> ReportWindow {
    let mut window = ReportWindow::default();
    window.closed(at_micros(0));
    window
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the controller stamps reports with a u32 microsecond clock that wraps around"
)]
fn the_device_clock_may_wrap_around() {
    let mut window = opened_window();
    let start = u32::MAX - 4000;
    (0..10u64).for_each(|report| {
        window.record_report(stamped_report(
            1000 + report * 4000,
            start.wrapping_add((report * 4000) as u32),
        ));
    });
    let DeviceClock::Present(sent) = window.closed(at_micros(40_000)).unwrap().device_clock else {
        panic!("expected a device clock");
    };
    assert_eq!(sent.lost_share.get::<percent>().round() as i64, 0);
}
