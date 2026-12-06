use std::{iter::once, time::Duration};

use chrono::{DateTime, Locale, Utc};
use iced::Element;
use maud::Markup;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, dictionary_table, headed_table,
            hover_card_figure_payloads::ThreadCell, hover_card_source_delivery::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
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
use sottomano_toml_config::severity::{Crossing, Severity, SeverityLimits};
use uom::si::{
    f64::{Ratio, ThermodynamicTemperature},
    ratio::ratio,
    thermodynamic_temperature::degree_celsius,
};

use super::{
    ComputeGroup, ComputeGroupNode, ComputeInteraction, ComputeSource,
    chiplet_live_state::ChipletLiveState,
    core_grid_sections::{CoreGridSection, PerCoreSample, cpu_ranges},
};
use crate::group_indicators::{
    group_indicator::{GroupIndicator, IndicatorRefresh},
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::GroupEvent,
    panel_node::{
        BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode, source_node::SourceNode,
    },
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
        .also_from_menu_handle()
        .with_state_toast(
            SeverityToast::new(Severity::Critical, "CPU overheating")
                .with_body(temperature_toast_text(temperature, clock, locale)),
        )
}

pub(super) fn temperature_indicator(
    temperature: &Temperature,
    clock: Clock,
    locale: Locale,
) -> GroupIndicator<'_> {
    GroupIndicator::glyph_only(
        Temperature::NAME,
        Phosphor::ThermometerSimple(Weight::Regular).into(),
    )
    .with_alert(temperature_alert(temperature, clock, locale))
    .with_readout(IndicatorReadout {
        label: ReadoutLabel::Labeled(celsius_text(temperature.hottest())),
        gauge: ReadoutGauge::Ungauged,
        badge: ReadoutBadge::Unbadged,
    })
    .with_hover_card(Box::new(move |_| temperature_hover_card(temperature)))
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
    pub fn core_temperature_sections(&self, temperatures: &CpuCoreTemperatures) -> Vec<Section> {
        vec![
            CoreGridSection {
                topology: &temperatures.topology,
                samples: &temperatures.cores,
            }
            .section(
                SectionTitle::captioned(
                    "Cores",
                    "Each square is one physical core in core-number order, not die position, \
                     split into its hardware threads; bar height shows the core's sensor against \
                     the critical threshold.",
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
            ),
        ]
    }
}

impl ComputeGroup {
    pub(super) fn cpu_temperature_rows(
        &self,
        clock: Clock,
        locale: Locale,
    ) -> Vec<GroupIndicator<'_>> {
        self.cpu_temperature
            .indicator_rows(
                |held_snapshot| temperature_indicator(held_snapshot, clock, locale).when_shown(),
                CPU_TEMPERATURE_GLYPH.into(),
            )
            .into_iter()
            .map(|temperature_row| self.wired_cpu_temperature_indicator(temperature_row))
            .collect()
    }

    fn wired_cpu_temperature_indicator<'view>(
        &'view self,
        temperature_row: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        temperature_row
            .with_hover_card(Box::new(move |_| self.cpu_temperature_card()))
            .refreshed_by(ComputeInteraction::Refresh(ComputeSource::CpuTemperature))
    }

    fn cpu_temperature_card(&self) -> Vec<Section> {
        let live = self.live();
        let mut sections = self
            .cpu_temperature
            .sections_described_by(temperature_hover_card);
        sections.extend(self.cpu_clock.sections_described_by(|cpu_clock| {
            hardware_throttling_sections(&cpu_clock.thermal_throttle_activity)
        }));
        sections.extend(
            self.core_temperatures
                .sections_described_by(|temperatures| live.core_temperature_sections(temperatures)),
        );
        sections
    }
}

pub struct CpuTemperatureRow<'model> {
    pub group: ComputeGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for CpuTemperatureRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, _clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = self.group;
        vec![Box::new(SourceNode {
            key: NodeKey::Source {
                owner: Box::new(self.key()),
                source: CpuCoreTemperatures::NAME,
            },
            liveness: Liveness::Closed,
            subscribe: || super::core_temperatures_card_sources(group.config),
        }) as BoxedNode<'model>]
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
