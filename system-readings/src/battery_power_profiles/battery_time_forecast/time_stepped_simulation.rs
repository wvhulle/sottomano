use std::{ops::ControlFlow, time::Duration};

use uom::si::{
    f64::{Energy, Power, Time},
    time::second,
};

use crate::battery_power_profiles::battery_time_forecast::{Estimate, LatestBound};

const STEP: Duration = Duration::from_mins(1);
const GIVE_UP_AFTER: Duration = Duration::from_hours(72);
const DEVIATION_FADE: Duration = Duration::from_mins(15);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Scenario {
    Typical,
    Fading,
    Persisting,
}

impl Scenario {
    pub(super) fn deviation_after(self, now: Power, elapsed: Duration) -> Power {
        match self {
            Scenario::Typical => Power::default(),
            Scenario::Fading => now * (-elapsed.as_secs_f64() / DEVIATION_FADE.as_secs_f64()).exp(),
            Scenario::Persisting => now,
        }
    }
}

pub(super) fn time_to_move(
    energy: Energy,
    power_at: impl Fn(Duration, Energy) -> Option<Power>,
) -> Option<Duration> {
    let step = Time::new::<second>(STEP.as_secs_f64());
    let outcome = (0..)
        .map(|steps| STEP * steps)
        .take_while(|elapsed| *elapsed < GIVE_UP_AFTER)
        .try_fold(Energy::default(), |moved, elapsed| {
            let Some(power) = power_at(elapsed, moved).filter(|power| *power > Power::default())
            else {
                return ControlFlow::Break(None);
            };
            let after_step = moved + power * step;
            if after_step < energy {
                return ControlFlow::Continue(after_step);
            }
            let remainder = ((energy - moved) / power).get::<second>();
            ControlFlow::Break(Some(elapsed + Duration::from_secs_f64(remainder)))
        });
    match outcome {
        ControlFlow::Break(finished) => finished,
        ControlFlow::Continue(_) => None,
    }
}

pub(super) fn estimate(time_in: impl Fn(Scenario) -> Option<Duration>) -> Option<Estimate> {
    let fading = time_in(Scenario::Fading)?;
    let bounds = [Scenario::Typical, Scenario::Persisting].map(time_in);
    let earliest = bounds.into_iter().flatten().fold(fading, Duration::min);
    let slowest = bounds
        .into_iter()
        .collect::<Option<Vec<_>>>()
        .map(|bounds| bounds.into_iter().fold(fading, Duration::max));
    Some(Estimate {
        time: whole_minutes(fading),
        earliest: whole_minutes(earliest),
        latest: slowest.map_or(LatestBound::Unbounded, |slowest| {
            LatestBound::Within(whole_minutes(slowest))
        }),
    })
}

fn whole_minutes(duration: Duration) -> Duration {
    Duration::from_mins((duration.as_secs_f64() / 60.0).round() as u64)
}
