use sottomano_ctl::system_ids::ProcessId;
use uom::si::information_rate::mebibyte_per_second;

use super::*;

const RATE_TOLERANCE_BYTES_PER_SECOND: f64 = 1.0;

fn mebibytes_per_minute(mebibytes: f64) -> InformationRate {
    InformationRate::new::<mebibyte_per_second>(mebibytes / 60.0)
}

fn assert_rate_near(actual: InformationRate, expected: InformationRate) {
    assert!(
        (actual - expected).get::<byte_per_second>().abs() < RATE_TOLERANCE_BYTES_PER_SECOND,
        "{} B/s differs from {} B/s",
        actual.get::<byte_per_second>(),
        expected.get::<byte_per_second>()
    );
}

fn process_incarnation(pid: ProcessId, started: u64) -> ProcessIncarnation {
    ProcessIncarnation { pid, started }
}

fn resident_sample(pid: ProcessId, started: u64, mebibytes: u64) -> ProcessResident {
    ProcessResident {
        incarnation: process_incarnation(pid, started),
        command_name: format!("process-{pid}"),
        resident: ByteSize::mib(mebibytes),
    }
}

fn projection_after(used_mebibytes: &[u64], headroom_mebibytes: u64) -> Option<Duration> {
    let start = Instant::now();
    let mut window = MemoryTrendWindow::spanning(MemoryGrowthTrendConfig::default().trend_window);
    used_mebibytes
        .iter()
        .zip(0u64..)
        .map(|(used, tick)| {
            window
                .record_used(
                    start
                        + GROWTH_POLL_PERIOD * u32::try_from(tick).expect("test series are short"),
                    ByteSize::mib(*used),
                )
                .and_then(|used_rate| {
                    match projected_exhaustion(ByteSize::mib(headroom_mebibytes), used_rate) {
                        ExhaustionProjection::FullWithin(remaining) => Some(remaining),
                        ExhaustionProjection::BeyondProjection => None,
                    }
                })
        })
        .last()
        .flatten()
}

fn steadily_rising_mebibytes(start: u64, step: u64, sample_count: u64) -> Vec<u64> {
    (0..sample_count).map(|tick| start + step * tick).collect()
}

#[test]
fn rising_usage_projects_when_memory_runs_out() {
    let projection = projection_after(&steadily_rising_mebibytes(5_000, 100, 31), 3_000)
        .expect("rising usage projects exhaustion");
    assert_eq!(projection.as_secs(), 60);
}

#[test]
fn a_short_compile_burst_does_not_project_near_exhaustion() {
    let flat_then_burst: Vec<u64> =
        [vec![5_000; 50], steadily_rising_mebibytes(5_200, 200, 10)].concat();
    let projection = projection_after(&flat_then_burst, 8_000);
    assert!(
        projection.is_none_or(|remaining| remaining > Duration::from_secs(300)),
        "{projection:?}"
    );
}

#[test]
fn a_reused_pid_is_not_growth() {
    let start = Instant::now();
    let mut window = MemoryTrendWindow::spanning(MemoryGrowthTrendConfig::default().trend_window);
    window.record_residents(start, vec![resident_sample(ProcessId::known(7), 100, 100)]);
    let growing = window.record_residents(
        start + Duration::from_secs(10),
        vec![resident_sample(ProcessId::known(7), 200, 4_000)],
    );
    assert!(growing.is_empty());
}

#[test]
fn a_growing_process_is_listed() {
    let start = Instant::now();
    let mut window = MemoryTrendWindow::spanning(MemoryGrowthTrendConfig::default().trend_window);
    window.record_residents(
        start,
        vec![
            resident_sample(ProcessId::known(7), 100, 100),
            resident_sample(ProcessId::known(8), 100, 500),
        ],
    );
    let growing = window.record_residents(
        start + Duration::from_mins(1),
        vec![
            resident_sample(ProcessId::known(7), 100, 160),
            resident_sample(ProcessId::known(8), 100, 400),
        ],
    );
    let [only_grown] = growing.as_slice() else {
        panic!("expected one growing process: {growing:?}");
    };
    assert_eq!(only_grown.pid, ProcessId::known(7));
    assert_eq!(only_grown.resident, ByteSize::mib(160));
    assert_rate_near(only_grown.growth_rate, mebibytes_per_minute(60.0));
}

#[test]
fn falling_usage_has_a_negative_rate_and_no_exhaustion() {
    let start = Instant::now();
    let mut window = MemoryTrendWindow::spanning(MemoryGrowthTrendConfig::default().trend_window);
    let falling_rate = [6_000u64, 5_900, 5_800, 5_700]
        .iter()
        .zip(0u32..)
        .map(|(used, tick)| {
            window.record_used(start + Duration::from_mins(1) * tick, ByteSize::mib(*used))
        })
        .last()
        .flatten()
        .expect("four samples measure a rate");
    let MemoryUsageTrend::Measured {
        used_rate,
        exhaustion: ExhaustionProjection::BeyondProjection,
    } = measured_usage_trend(falling_rate, ByteSize::gib(8))
    else {
        panic!("falling usage projects exhaustion: {falling_rate:?}");
    };
    assert_rate_near(used_rate, mebibytes_per_minute(-100.0));
}

#[test]
fn too_few_samples_are_still_measuring() {
    let mut window = MemoryTrendWindow::spanning(MemoryGrowthTrendConfig::default().trend_window);
    assert_eq!(window.record_used(Instant::now(), ByteSize::gib(2)), None);
}
