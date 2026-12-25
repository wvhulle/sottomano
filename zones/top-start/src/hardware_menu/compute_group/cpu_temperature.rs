use std::{iter::once, time::Duration};

use chrono::{DateTime, Utc};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, ToastingState,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table, headed_table,
            hover_card_figure_payloads::ThreadCell, shown_hover_card::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_durations::duration_text, localized_quantities::Quantity},
    notification_toasts::{
        ongoing_toast::{SeverityToast, moment_text},
        toast_body::definition_list,
    },
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::{
        cpu_temperature::{
            CoreTemperature, CpuCoreTemperatures, CpuCoreTemperaturesSource, CpuTemperatureSource,
            CriticalOnset, Temperature, ThrottleLimit, cpu_thresholds,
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
    chiplet_live_state::{ChipletLiveState, CpuTemperatureFromParent},
    core_grid_sections::{CoreGridSection, PerCoreSample, cpu_ranges},
};
use crate::hardware_menu::compute_group::CpuClock;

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

pub struct CpuTemperature {
    pub core_temperatures: LatestSourceValue<CpuCoreTemperaturesSource>,
    pub state: ToastingState,
}

#[derive(Debug, Clone)]
pub enum CpuTemperatureMessage {
    CoreTemperatures(
        Result<CpuCoreTemperatures, <CpuCoreTemperaturesSource as Source>::SourceError>,
    ),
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
}

impl PanelNode for CpuTemperature {
    type Message = CpuTemperatureMessage;
    type FromParent<'parent> = CpuTemperatureFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CpuTemperatureMessage> {
        fn value_view<'node>(
            config: &'node Config,
            temperature: &'node LatestSourceValue<CpuTemperatureSource>,
        ) -> Element<'node, CpuTemperatureMessage> {
            NodeValue::from(temperature).view(config, |temperature| {
                panel_figures(&config.theme.font, celsius_text(temperature.hottest())).into()
            })
        }

        fn icon_view<'node>(
            config: &Config,
            temperature: &LatestSourceValue<CpuTemperatureSource>,
            state: &IndicatorState,
            clock: Clock,
        ) -> Element<'node, CpuTemperatureMessage> {
            let look = match temperature.get() {
                Some(temperature) => StatusLook {
                    severity: temperature.thresholds().level(temperature.hottest()),
                    ..StatusLook::default()
                },
                None => StatusLook::default(),
            };
            let look = state.recovery.shown_look(look, clock);

            IconGlyph::from(CPU_TEMPERATURE_GLYPH)
                .view(config.theme.font.icon_size_px, look.glyph_color())
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| {
                        icon_view(
                            config,
                            from_parent.temperature,
                            &self.state.indicator,
                            clock,
                        )
                    })
                    .value(value_view(config, from_parent.temperature))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(
                config,
                from_parent.temperature,
                &self.state.indicator,
                clock,
            ))
            .value(value_view(config, from_parent.temperature))
            .view(&self.state.indicator, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent.temperature),
        }
    }

    fn update(
        &mut self,
        message: CpuTemperatureMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CpuTemperatureMessage> {
        match message {
            CpuTemperatureMessage::CoreTemperatures(delivery) => {
                self.core_temperatures.receive(delivery, clock);
                NodeAction::None
            }
            CpuTemperatureMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<CpuTemperatureMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Open => source_subscription(CpuCoreTemperaturesSource {
                overrides: config
                    .panel_menus
                    .hardware
                    .compute
                    .temperature_sensors
                    .overrides(),
            })
            .map(CpuTemperatureMessage::CoreTemperatures),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}

impl CardedNode for CpuTemperature {
    fn name(&self) -> NodeName {
        NodeName::fixed(CpuTemperatureSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let live = from_parent.live;
        let sections: Vec<Section> = {
            let throttling = live
                .clock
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
                                "Time in the recent window during which the CPU slowed its own \
                                 clock because it ran hot, and that time as a share of the window."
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
                });
            vec![
                from_parent.temperature.section(temperature_section),
                throttling,
                self.core_temperatures
                    .section(|temperatures| live.core_temperature_section(temperatures)),
            ]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
