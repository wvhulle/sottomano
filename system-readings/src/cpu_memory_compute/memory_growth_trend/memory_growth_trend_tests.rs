use sottomano_system_ids::ProcessId;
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

fn trend_window() -> Duration {
    MemoryGrowthTrendConfig::default().trend_window
}

fn used_rate_after(used_mebibytes: &[u64], poll_period: Duration) -> InformationRate {
    let start = Instant::now();
    let (first_used, later_used) = used_mebibytes
        .split_first()
        .expect("test series have a first sample");
    let mut smoothed_trend =
        SmoothedMemoryTrend::started(trend_window(), start, ByteSize::mib(*first_used), &[]);
    later_used.iter().zip(1u32..).for_each(|(used, tick)| {
        smoothed_trend.advanced(start + poll_period * tick, ByteSize::mib(*used), Vec::new());
    });
    smoothed_trend.used.rate()
}

fn projection_after(used_mebibytes: &[u64], headroom_mebibytes: u64) -> ExhaustionProjection {
    projected_exhaustion(
        ByteSize::mib(headroom_mebibytes),
        used_rate_after(used_mebibytes, GROWTH_POLL_PERIOD),
    )
}

fn steadily_rising_mebibytes(start: u64, step: u64, sample_count: u64) -> Vec<u64> {
    (0..sample_count).map(|tick| start + step * tick).collect()
}

#[test]
fn rising_usage_projects_when_memory_runs_out() {
    let ExhaustionProjection::FullWithin(remaining) =
        projection_after(&steadily_rising_mebibytes(5_000, 100, 31), 3_000)
    else {
        panic!("rising usage projects exhaustion");
    };
    assert_eq!(remaining.as_secs(), 60);
}

#[test]
fn a_short_compile_burst_does_not_project_near_exhaustion() {
    let flat_then_burst: Vec<u64> =
        [vec![5_000; 50], steadily_rising_mebibytes(5_200, 200, 10)].concat();
    let projection = projection_after(&flat_then_burst, 8_000);
    assert!(
        match projection {
            ExhaustionProjection::FullWithin(remaining) => remaining > Duration::from_secs(300),
            ExhaustionProjection::BeyondProjection => true,
        },
        "{projection:?}"
    );
}

#[test]
fn falling_usage_has_a_negative_rate_and_no_exhaustion() {
    let falling_rate = used_rate_after(&[6_000, 5_900, 5_800, 5_700], Duration::from_mins(1));
    let MemoryUsageTrend::Measured {
        used_rate,
        exhaustion: ExhaustionProjection::BeyondProjection,
    } = measured_usage_trend(falling_rate, ByteSize::gib(8))
    else {
        panic!("falling usage projects exhaustion: {falling_rate:?}");
    };
    assert_rate_near(used_rate, mebibytes_per_minute(-100.0));
}

fn changing_after(
    first_residents: &[ProcessResident],
    later_residents: Vec<ProcessResident>,
    elapsed: Duration,
) -> Vec<ChangingMemoryProcess> {
    let start = Instant::now();
    let mut smoothed_trend =
        SmoothedMemoryTrend::started(trend_window(), start, ByteSize::gib(2), first_residents);
    smoothed_trend.advanced(start + elapsed, ByteSize::gib(2), later_residents)
}

#[test]
fn a_reused_pid_is_not_growth() {
    let changing = changing_after(
        &[resident_sample(ProcessId::known(7), 100, 100)],
        vec![resident_sample(ProcessId::known(7), 200, 4_000)],
        Duration::from_secs(10),
    );
    assert!(changing.is_empty(), "{changing:?}");
}

#[test]
fn changing_processes_are_listed_by_magnitude() {
    let changing = changing_after(
        &[
            resident_sample(ProcessId::known(7), 100, 100),
            resident_sample(ProcessId::known(8), 100, 500),
        ],
        vec![
            resident_sample(ProcessId::known(7), 100, 160),
            resident_sample(ProcessId::known(8), 100, 400),
        ],
        Duration::from_mins(1),
    );
    let [shrinking, growing] = changing.as_slice() else {
        panic!("expected two changing processes: {changing:?}");
    };
    assert_eq!(shrinking.pid, ProcessId::known(8));
    assert_eq!(shrinking.resident, ByteSize::mib(400));
    assert_rate_near(shrinking.change_rate, mebibytes_per_minute(-100.0));
    assert_eq!(growing.pid, ProcessId::known(7));
    assert_rate_near(growing.change_rate, mebibytes_per_minute(60.0));
}

#[test]
fn an_unchanged_process_is_not_listed() {
    let changing = changing_after(
        &[resident_sample(ProcessId::known(7), 100, 100)],
        vec![resident_sample(ProcessId::known(7), 100, 100)],
        Duration::from_secs(2),
    );
    assert!(changing.is_empty(), "{changing:?}");
}

#[test]
fn a_new_process_is_listed_after_two_samples() {
    let start = Instant::now();
    let mut smoothed_trend = SmoothedMemoryTrend::started(
        trend_window(),
        start,
        ByteSize::gib(2),
        &[resident_sample(ProcessId::known(7), 100, 100)],
    );
    let first_seen = smoothed_trend.advanced(
        start + GROWTH_POLL_PERIOD,
        ByteSize::gib(2),
        vec![
            resident_sample(ProcessId::known(7), 100, 100),
            resident_sample(ProcessId::known(9), 300, 200),
        ],
    );
    assert!(first_seen.is_empty(), "{first_seen:?}");
    let second_seen = smoothed_trend.advanced(
        start + GROWTH_POLL_PERIOD * 2,
        ByteSize::gib(2),
        vec![
            resident_sample(ProcessId::known(7), 100, 100),
            resident_sample(ProcessId::known(9), 300, 220),
        ],
    );
    let [new_process] = second_seen.as_slice() else {
        panic!("expected the new process: {second_seen:?}");
    };
    assert_eq!(new_process.pid, ProcessId::known(9));
    assert_rate_near(new_process.change_rate, mebibytes_per_minute(600.0));
}

#[test]
fn the_first_poll_is_still_measuring() {
    let mut trend_state = PreparedOnce::Unprepared;
    let growth = read_memory_growth(
        &mut trend_state,
        &MemoryGrowthTrendConfig::default(),
        Instant::now(),
    )
    .expect("this machine has /proc");
    assert_eq!(growth.trend, MemoryUsageTrend::Measuring);
}
