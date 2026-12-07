use std::{iter::once, time::Duration};

use chrono::{DateTime, Utc};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, dictionary_table, headed_table,
            hover_card_figure_payloads::ThreadCell,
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
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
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
    ComputeReadings,
    chiplet_live_state::ChipletLiveState,
    core_grid_sections::{CoreGridSection, PerCoreSample, cpu_ranges},
};
use crate::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        HoverCarded, IndicatorState, Liveness, NodeAction, NodeCard, NodePlace, NodeStateMessage,
        NodeValue, PanelItem, PanelNode, PlacedReading,
    },
    subscribed_snapshot::SubscribedSnapshot,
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

pub struct CpuTemperature {
    pub core_temperatures: SubscribedSnapshot<CpuCoreTemperatures>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CpuTemperatureMessage {
    CoreTemperatures(SnapshotFetch<CpuCoreTemperatures>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CpuTemperatureMessage {
    fn from(message: NodeStateMessage) -> Self {
        CpuTemperatureMessage::State(message)
    }
}

impl CpuTemperature {
    #[must_use]
    pub fn temperature_alert<Message>(
        &self,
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
        NodeAlert::from(status_look)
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
                SeverityToast::new(Severity::Critical, "CPU overheating").with_body(toast_text),
            )
    }
}

impl PanelNode for CpuTemperature {
    type Message = CpuTemperatureMessage;
    type Input<'input> = PlacedReading<'input, ComputeReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, ComputeReadings>,
    ) -> Element<'node, CpuTemperatureMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node ComputeReadings,
        ) -> Element<'node, CpuTemperatureMessage> {
            NodeValue::from(&readings.cpu_temperature).view(config, |temperature| {
                panel_text(&config.theme.font, celsius_text(temperature.hottest())).into()
            })
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &ComputeReadings,
        ) -> Element<'node, CpuTemperatureMessage> {
            let look = match readings.cpu_temperature.get() {
                Some(temperature) => StatusLook {
                    severity: temperature.thresholds().level(temperature.hottest()),
                    ..StatusLook::default()
                },
                None => StatusLook::default(),
            };

            IconGlyph::from(CPU_TEMPERATURE_GLYPH)
                .view(config.theme.font.icon_size_px, look.glyph_color())
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, input.reading))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, input.reading))
                .value(value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading),
        }
    }

    fn update(
        &mut self,
        message: CpuTemperatureMessage,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<CpuTemperatureMessage> {
        match message {
            CpuTemperatureMessage::CoreTemperatures(delivery) => {
                self.core_temperatures.receive(delivery, clock);
                NodeAction::None
            }
            CpuTemperatureMessage::State(message) => self.state.update(message),
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<CpuTemperatureMessage> {
        match self.state.liveness() {
            Liveness::Open => snapshot_subscription::<CpuCoreTemperatures>(
                config
                    .panel_menus
                    .hardware
                    .compute
                    .temperature_sensors
                    .overrides(),
            )
            .map(CpuTemperatureMessage::CoreTemperatures),
            Liveness::Pinned | Liveness::Watched | Liveness::Closed => Subscription::none(),
        }
    }
}

impl HoverCarded for CpuTemperature {
    type CardInput<'input> = PlacedReading<'input, ComputeReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(Temperature::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = 'sections: {
            let live = readings.live();
            let throttling = readings.cpu_clock.sections_described_by(|cpu_clock| {
                let activity = &cpu_clock.thermal_throttle_activity;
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
                        "Time in the recent window during which the CPU slowed its own clock \
                         because it ran hot, and that time as a share of the window.",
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
            });
            let core_temperatures = self
                .core_temperatures
                .section_described_by(|temperatures| live.core_temperature_section(temperatures));
            readings
                .cpu_temperature
                .sections_described_by(temperature_hover_card)
                .into_iter()
                .chain(throttling)
                .chain([core_temperatures])
                .collect()
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
