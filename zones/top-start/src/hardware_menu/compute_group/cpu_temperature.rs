use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    iter::once,
    ops::Index,
    time::Duration,
};

use chrono::{DateTime, Utc};
use corredo::popovers::ControlledValue;
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, SectionNode,
        panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, headed_table},
        keyed_record_table::ColumnHeading,
        latest_source_value::LatestSourceValue,
    },
    localized_text::localized_durations::duration_text,
    notification_toasts::{
        ongoing_toast::{SeverityToast, moment_text},
        toast_body::definition_list,
    },
    shell_theme::{status_look::StatusLook, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::{
        cpu_temperature::{
            CpuCoreTemperaturesSource, CpuTemperatureSource, CriticalOnset, Temperature,
        },
        intel_thermal_throttle_counters::ThermalThrottleActivity,
        temperature_thresholds::celsius_text,
    },
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};

use super::{
    ComputeGroup, ComputeIndicatorMessage, ComputeInput,
    core_grid_sections::cpu_ranges,
    temperature_card_tables::{ThermalThrottling, ThrottleScopeRow, temperature_section},
};

const CPU_TEMPERATURE_GLYPH: Phosphor = Phosphor::ThermometerSimple(Weight::Regular);

const SUSTAINED_CRITICAL: Duration = Duration::from_secs(30);

pub struct CpuTemperature {
    pub state: ChildState,
    pub core_temperatures: LatestSourceValue<CpuCoreTemperaturesSource>,
    pub sections: BTreeMap<CpuTemperatureSection, SectionNode<CpuTemperature>>,
}

fn temperature_alert<Message>(
    temperature: &Temperature,
    config: &Config,
    clock: Clock,
) -> NodeAlert<Message> {
    let locale = config.calendar.locale;
    let thresholds = temperature.thresholds();
    let critical_sustained = matches!(
        temperature.critical_since,
        CriticalOnset::CriticalSince(since) if clock
            .wall
            .duration_since(since)
            .is_ok_and(|held| held >= SUSTAINED_CRITICAL)
    );
    let status_look = StatusLook {
        severity: match thresholds.level(temperature.hottest()) {
            Severity::Critical if !critical_sustained => Severity::Warning,
            level => level,
        },
        ..StatusLook::default()
    };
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
    let toast_text = definition_list(
        sensor
            .into_iter()
            .chain([("Temperature", celsius_text(temperature.hottest()))])
            .chain(above_since)
            .chain([(
                "Critical threshold",
                thresholds.basis.text(thresholds.critical),
            )]),
    );
    NodeAlert::new(
        status_look,
        SeverityToast::new(Severity::Critical, "CPU overheating").with_body(toast_text),
    )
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
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CpuTemperatureSection {
    Sensors,
    ThermalThrottling,
    CoreTemperatures,
}

impl Default for CpuTemperature {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            core_temperatures: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    CpuTemperatureSection::Sensors,
                    SectionNode::<CpuTemperature>::listed(
                        CpuTemperatureSource::NAME,
                        sensors_section,
                    ),
                ),
                (
                    CpuTemperatureSection::ThermalThrottling,
                    SectionNode::<CpuTemperature>::listed("Thermal throttling", throttling_section),
                ),
                (
                    CpuTemperatureSection::CoreTemperatures,
                    SectionNode::<CpuTemperature>::listed(
                        CpuCoreTemperaturesSource::NAME,
                        CpuTemperature::core_temperatures_section,
                    ),
                ),
            ]),
        }
    }
}

impl Display for CpuTemperature {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(CpuTemperatureSource::NAME)
    }
}

impl CpuTemperature {
    fn core_temperatures_section(
        &self,
        input: ComputeInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> Section {
        let live = input.readings.live();
        self.core_temperatures
            .section(|temperatures| live.core_temperature_section(temperatures))
    }
}

fn sensors_section(
    _node: &CpuTemperature,
    input: ComputeInput<'_>,
    _config: &Config,
    _clock: Clock,
) -> Section {
    input.readings.temperature.section(temperature_section)
}

fn throttling_section(
    _node: &CpuTemperature,
    input: ComputeInput<'_>,
    _config: &Config,
    _clock: Clock,
) -> Section {
    let live = input.readings.live();
    live.clock
        .titled_section("Thermal throttling", |cpu_clock_value| {
            let throttling = &ThermalThrottling::from(cpu_clock_value);
            {
                let activity = &throttling.activity;
                let ThermalThrottleActivity::Throttling {
                    package,
                    throttled_cores,
                } = activity
                else {
                    return SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph(
                            "no throttling in the recent window".into(),
                        ),
                    };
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
                SectionBody {
                    caption: Caption::Captioned(
                        "Time in the recent window during which the CPU slowed its own clock \
                         because it ran hot, and that time as a share of the window."
                            .into(),
                    ),
                    content: SectionContent::Table(headed_table(
                        [
                            ColumnHeading::titled("CPUs"),
                            ColumnHeading::titled("Throttled"),
                            ColumnHeading::titled("Share"),
                        ],
                        once(package_row).chain(core_row),
                    )),
                }
            }
        })
}

impl Index<CpuTemperatureSection> for CpuTemperature {
    type Output = SectionNode<CpuTemperature>;

    fn index(&self, section: CpuTemperatureSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CpuTemperature {
    type ChildKey = CpuTemperatureSection;
    type Child = SectionNode<CpuTemperature>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ComputeInput<'parent>;
    type Message = ComputeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CpuTemperatureSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ComputeGroup> for CpuTemperature {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        input: ComputeInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, ComputeIndicatorMessage> {
        let look = match input.readings.temperature.get() {
            Some(temperature) => StatusLook {
                severity: temperature.thresholds().level(temperature.hottest()),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };
        let look = self.state.indicator().recovery.shown_look(look, clock);
        IconGlyph::from(CPU_TEMPERATURE_GLYPH)
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        input: ComputeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ComputeIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&input.readings.temperature).view(
            config,
            |temperature| {
                panel_figures(&config.theme.font, celsius_text(temperature.hottest())).into()
            },
        ))
    }

    fn update(
        &mut self,
        message: ComputeIndicatorMessage,
        _input: ComputeInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ComputeIndicatorMessage>> {
        if let ComputeIndicatorMessage::CoreTemperatures(delivery) = message {
            self.core_temperatures.receive(delivery, clock);
        }
        NodeAction::None
    }

    fn reading_changed(
        &mut self,
        input: ComputeInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ComputeIndicatorMessage>> {
        match input.readings.temperature.get() {
            Some(temperature) => self.state.raised(
                temperature_alert(temperature, config, clock),
                self.to_string(),
                config,
                clock,
                input.group_state,
            ),
            None => NodeAction::None,
        }
    }

    fn subscription(
        &self,
        _input: ComputeInput<'_>,
        liveness: Liveness,
        config: &Config,
    ) -> Subscription<ComputeIndicatorMessage> {
        match liveness {
            Liveness::Open => source_subscription(CpuCoreTemperaturesSource {
                overrides: config
                    .panel_menus
                    .hardware
                    .compute
                    .temperature_sensors
                    .overrides(),
            })
            .map(ComputeIndicatorMessage::CoreTemperatures),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}
