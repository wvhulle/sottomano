use super::*;

fn process_incarnation(pid: i32, started: u64) -> ProcessIncarnation {
    ProcessIncarnation { pid, started }
}

fn resident_sample(pid: i32, started: u64, mebibytes: u64) -> ProcessResident {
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
                .filter(|bytes_per_second| *bytes_per_second > 0.0)
                .and_then(|bytes_per_second| {
                    match projected_exhaustion(ByteSize::mib(headroom_mebibytes), bytes_per_second)
                    {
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
    window.record_residents(start, vec![resident_sample(7, 100, 100)]);
    let growing = window.record_residents(
        start + Duration::from_secs(10),
        vec![resident_sample(7, 200, 4_000)],
    );
    assert!(growing.is_empty());
}
