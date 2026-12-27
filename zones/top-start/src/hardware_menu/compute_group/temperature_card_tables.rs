use sottomano_surfaces::{
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, dictionary_table, hover_card_figure_payloads::ThreadCell,
        },
        keyed_record_table::TableRecord,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::cpu_memory_compute::{
    cpu_temperature::{
        CoreTemperature, CpuCoreTemperatures, Temperature, ThrottleLimit, cpu_thresholds,
    },
    intel_thermal_throttle_counters::{ThermalThrottleActivity, ThrottledTime},
};
use sottomano_toml_config::severity::Severity;
use uom::si::{
    f64::{Ratio, ThermodynamicTemperature},
    ratio::ratio,
    thermodynamic_temperature::degree_celsius,
};

use super::{
    chiplet_live_state::ChipletLiveState,
    core_grid_sections::{CoreGridSection, PerCoreSample},
};
use crate::hardware_menu::compute_group::CpuClock;

impl PerCoreSample for CoreTemperature {
    fn core_index(&self) -> u32 {
        self.core
    }

    fn thread_cell(&self) -> ThreadCell {
        let thresholds = cpu_thresholds(self.limit, self.overrides);
        ThreadCell {
            fill: Ratio::new::<ratio>(
                self.temperature.get::<degree_celsius>()
                    / thresholds.critical.get::<degree_celsius>(),
            ),
            level: thresholds.level(self.temperature),
        }
    }
}

pub(super) fn temperature_section(temperature: &Temperature) -> SectionBody {
    let mut chips: Vec<&str> = temperature
        .samples
        .iter()
        .map(|sample| sample.chip.as_str())
        .collect();
    chips.dedup();
    let chiplet_rows = temperature
        .samples
        .iter()
        .filter(|sample| sample.label.starts_with("Tccd"))
        .map(|sample| {
            LabeledValue::new(
                sample.label.clone(),
                Quantity::temperature(sample.temperature),
            )
        });
    let throttle_row = match temperature.throttle_limit {
        ThrottleLimit::ThrottlesAt(throttle) => Some(LabeledValue::new(
            "Throttles at",
            Quantity::temperature(throttle),
        )),
        ThrottleLimit::Unreported => None,
    };
    SectionBody::from(dictionary_table(
        [
            Some(LabeledValue::new("Chips", chips.join(", "))),
            Some(LabeledValue::new(
                "Samples",
                Quantity::count(temperature.samples.len()),
            )),
            temperature
                .lowest()
                .map(|lowest| LabeledValue::new("Min", Quantity::temperature(lowest))),
            Some(LabeledValue::new(
                "Avg",
                Quantity::temperature(temperature.average()),
            )),
            Some(LabeledValue::new(
                "Max",
                Quantity::temperature(temperature.hottest()),
            )),
        ]
        .into_iter()
        .flatten()
        .chain(chiplet_rows)
        .chain(throttle_row),
    ))
}

pub(super) struct ThrottleScopeRow {
    pub(super) scope: &'static str,
    pub(super) cpus: String,
    pub(super) throttled_time: ThrottledTime,
}

impl From<ThrottleScopeRow> for TableRecord<3> {
    fn from(row: ThrottleScopeRow) -> Self {
        TableRecord::with_cells(
            row.scope,
            [
                row.cpus.into(),
                ValueCell::duration(row.throttled_time.throttled),
                Quantity::share(row.throttled_time.share_of_window).into(),
            ],
        )
        .level(Severity::Warning)
    }
}

impl ChipletLiveState<'_> {
    pub fn core_temperature_section(&self, temperatures: &CpuCoreTemperatures) -> SectionBody {
        SectionBody {
            caption: Caption::Captioned(
                "Each square is one physical core in core-number order, not die position, split \
                 into its hardware threads; bar height shows the core's sensor against the \
                 critical threshold."
                    .into(),
            ),
            ..CoreGridSection {
                topology: &temperatures.topology,
                samples: &temperatures.cores,
            }
            .body(
                |group| self.title(group),
                |_, members| {
                    members
                        .iter()
                        .map(|sample| sample.temperature)
                        .reduce(ThermodynamicTemperature::max)
                        .map(|hottest| LabeledValue::new("Hottest", Quantity::temperature(hottest)))
                        .into_iter()
                        .collect()
                },
            )
        }
    }
}

pub struct ThermalThrottling {
    pub activity: ThermalThrottleActivity,
}

impl From<&CpuClock> for ThermalThrottling {
    fn from(cpu_clock: &CpuClock) -> Self {
        ThermalThrottling {
            activity: cpu_clock.thermal_throttle_activity.clone(),
        }
    }
}
