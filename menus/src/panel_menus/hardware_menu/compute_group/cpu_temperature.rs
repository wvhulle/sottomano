use std::{iter::once, time::Duration};

use chrono::{DateTime, Locale, Utc};
use iced::Subscription;
use maud::Markup;
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, dictionary_table, headed_table,
            hover_card_figure_payloads::ThreadCell, hover_card_source_delivery::AlertWatch,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_durations::duration_text, localized_quantities::Quantity},
    notification_toasts::{
        ongoing_toast::{SeverityToast, moment_text},
        toast_body::definition_list,
    },
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::{
        cpu_temperature::{
            CoreTemperature, CpuCoreTemperatures, CriticalOnset, Temperature, ThrottleLimit,
            cpu_thresholds,
        },
        intel_thermal_throttle_counters::{ThermalThrottleActivity, ThrottledTime},
        temperature_thresholds::celsius_text,
    },
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};
use uom::si::{
    f64::{Ratio, ThermodynamicTemperature},
    ratio::ratio,
    thermodynamic_temperature::degree_celsius,
};

use super::{
    ComputeGroup, ComputeInteraction, ComputeMessage,
    chiplet_live_state::ChipletLiveState,
    core_grid_sections::{CoreGridSection, PerCoreSample, cpu_ranges},
};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{CardSection, ErasedNode, ErasedSection, Held, Indicator, PanelNode, Refresh},
};

const CPU_TEMPERATURE_GLYPH: Phosphor = Phosphor::ThermometerSimple(Weight::Regular);

const SUSTAINED_CRITICAL: Duration = Duration::from_secs(30);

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

fn temperature_state(temperature: &Temperature, clock: Clock) -> StatusLook {
    let critical_sustained = matches!(
        temperature.critical_since,
        CriticalOnset::CriticalSince(since) if clock
            .wall
            .duration_since(since)
            .is_ok_and(|held| held >= SUSTAINED_CRITICAL)
    );
    StatusLook {
        severity: match temperature.thresholds().level(temperature.hottest()) {
            Severity::Critical if !critical_sustained => Severity::Warning,
            level => level,
        },
        ..StatusLook::default()
    }
}

fn temperature_toast_text(temperature: &Temperature, clock: Clock, locale: Locale) -> Markup {
    let thresholds = temperature.thresholds();
    let sensor = temperature
        .hottest_sample()
        .map(|sample| ("Sensor", format!("{} {}", sample.chip, sample.label)));
    let above_since = match temperature.critical_since {
        CriticalOnset::CriticalSince(since) => Some((
            "Above critical since",
            moment_text(DateTime::<Utc>::from(since), clock.utc(), locale),
        )),
        CriticalOnset::BelowCritical => None,
    };
    definition_list(
        sensor
            .into_iter()
            .chain([("Temperature", celsius_text(temperature.hottest()))])
            .chain(above_since)
            .chain([(
                "Critical threshold",
                thresholds.basis.text(thresholds.critical),
            )]),
    )
}

pub(crate) fn temperature_alert(
    temperature: &Temperature,
    clock: Clock,
    locale: Locale,
) -> IndicatorAlert {
    let thresholds = temperature.thresholds();
    IndicatorAlert::new(Temperature::NAME, temperature_state(temperature, clock))
        .limited_by(
            Crossing::Above,
            &SeverityLimits::from(thresholds),
            |limit| celsius_text(*limit),
        )
        .noting_critical(&format!(
            "for {} ({})",
            duration_text(SUSTAINED_CRITICAL, locale),
            thresholds.basis.text(thresholds.critical)
        ))
        .with_state_toast(
            SeverityToast::new(Severity::Critical, "CPU overheating")
                .with_body(temperature_toast_text(temperature, clock, locale)),
        )
}

pub(super) fn temperature_hover_card(temperature: &Temperature) -> Vec<Section> {
    let mut chips: Vec<&str> = temperature
        .samples
        .iter()
        .map(|sample| sample.chip.as_str())
        .collect();
    chips.dedup();
    let summary = Section::new(
        "Sensors",
        dictionary_table(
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
            .flatten(),
        ),
    );
    let threshold_section = Section::new(
        "Thresholds",
        dictionary_table(
            [match temperature.throttle_limit {
                ThrottleLimit::ThrottlesAt(throttle) => Some(LabeledValue::new(
                    "Throttles at",
                    Quantity::temperature(throttle),
                )),
                ThrottleLimit::Unreported => None,
            }]
            .into_iter()
            .flatten(),
        ),
    );
    vec![summary, threshold_section]
}

struct ThrottleScopeRow {
    scope: &'static str,
    cpus: String,
    throttled_time: ThrottledTime,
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

pub(super) fn hardware_throttling_sections(activity: &ThermalThrottleActivity) -> Vec<Section> {
    let ThermalThrottleActivity::Throttling {
        package,
        throttled_cores,
    } = activity
    else {
        return Vec::new();
    };
    let package_row = ThrottleScopeRow {
        scope: "Package",
        cpus: "all".to_owned(),
        throttled_time: *package,
    };
    let core_row = throttled_cores
        .iter()
        .map(|core| core.throttled_time)
        .max_by_key(|throttled_time| throttled_time.throttled)
        .map(|longest| ThrottleScopeRow {
            scope: "Core",
            cpus: cpu_ranges(throttled_cores.iter().map(|core| core.cpu)),
            throttled_time: longest,
        });
    vec![Section::new(
        SectionTitle::captioned(
            "Hardware throttling",
            "Time in the recent window during which the CPU slowed its own clock because it ran \
             hot, and that time as a share of the window.",
        ),
        headed_table(
            [
                ColumnHeading::titled("CPUs"),
                ColumnHeading::titled("Throttled"),
                ColumnHeading::titled("Share"),
            ],
            once(package_row).chain(core_row),
        ),
    )]
}

impl ChipletLiveState<'_> {
    pub fn core_temperature_section(&self, temperatures: &CpuCoreTemperatures) -> Section {
        CoreGridSection {
            topology: &temperatures.topology,
            samples: &temperatures.cores,
        }
        .section(
            SectionTitle::captioned(
                "Cores",
                "Each square is one physical core in core-number order, not die position, split \
                 into its hardware threads; bar height shows the core's sensor against the \
                 critical threshold.",
            ),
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

pub struct CpuTemperature<'model> {
    pub compute: &'model ComputeGroup,
}

impl<'model> PanelNode<'model> for CpuTemperature<'model> {
    type Message = ComputeMessage;
    type Interaction = ComputeInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(Temperature::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(CPU_TEMPERATURE_GLYPH.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let compute = self.compute;
        compute
            .cpu_temperature
            .sections_described_by(temperature_hover_card)
            .into_iter()
            .chain(compute.cpu_clock.sections_described_by(|cpu_clock| {
                hardware_throttling_sections(&cpu_clock.thermal_throttle_activity)
            }))
            .map(ErasedNode::from)
            .chain([ErasedSection(CoreTemperaturesSection { compute }).into()])
            .collect()
    }
}

impl<'model> Indicator<'model> for CpuTemperature<'model> {
    type Reading = Temperature;

    fn default_watch(&self) -> AlertWatch {
        AlertWatch::Watched
    }

    fn reading(&self) -> Held<'model, Temperature> {
        Held::from(&self.compute.cpu_temperature)
    }

    fn readout(
        &self,
        temperature: &'model Temperature,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(celsius_text(temperature.hottest())),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        temperature: &'model Temperature,
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorAlert {
        temperature_alert(temperature, clock, config.calendar.locale)
    }

    fn refresh(&self, config: &Config) -> Refresh<ComputeMessage, ComputeInteraction> {
        Refresh::Fetch(
            first_delivery::<Temperature>(
                config
                    .panel_menus
                    .hardware
                    .compute
                    .temperature_sensors
                    .clone(),
            )
            .map(ComputeMessage::CpuTemperature),
        )
    }
}

pub struct CoreTemperaturesSection<'model> {
    pub compute: &'model ComputeGroup,
}

impl<'model> PanelNode<'model> for CoreTemperaturesSection<'model> {
    type Message = ComputeMessage;
    type Interaction = ComputeInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(CpuCoreTemperatures::NAME)
    }

    fn source(&self, config: &Config) -> Subscription<ComputeMessage> {
        snapshot_subscription::<CpuCoreTemperatures>(
            config
                .panel_menus
                .hardware
                .compute
                .temperature_sensors
                .overrides(),
        )
        .map(ComputeMessage::CoreTemperaturesFetched)
    }
}

impl<'model> CardSection<'model> for CoreTemperaturesSection<'model> {
    fn section(&self, _clock: Clock) -> Section {
        let live = self.compute.live();
        self.compute
            .core_temperatures
            .section_described_by(|temperatures| live.core_temperature_section(temperatures))
    }
}
