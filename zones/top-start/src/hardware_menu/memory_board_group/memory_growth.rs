use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    iter::once,
    ops::Index,
    time::Duration,
};

use chrono::Locale;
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
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table, headed_table,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::{localized_durations::duration_text, localized_quantities::Quantity},
    notification_toasts::{
        ongoing_toast::{SeverityToast, ToastBody},
        toast_body::definition_list,
    },
    shell_theme::{status_look::StatusLook, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::memory_growth_trend::{
        ExhaustionProjection, MemoryGrowth, MemoryGrowthSource, MemoryUsageTrend,
    },
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity},
};

use super::{MemoryBoardGroup, MemoryIndicatorMessage, MemoryInput};

fn usage_trend_cell(trend: MemoryUsageTrend) -> ValueCell {
    match trend {
        MemoryUsageTrend::Measuring => ValueCell::from("measuring".to_owned()),
        MemoryUsageTrend::Measured { used_rate, .. } => {
            Quantity::size_change_per_minute(used_rate).into()
        }
    }
}

fn usage_trend_text(trend: MemoryUsageTrend, locale: Locale) -> String {
    match trend {
        MemoryUsageTrend::Measuring => "measuring".to_owned(),
        MemoryUsageTrend::Measured { used_rate, .. } => {
            Quantity::size_change_per_minute(used_rate).localized_text(locale)
        }
    }
}

fn near_exhaustion(growth: &MemoryGrowth) -> Option<Duration> {
    match growth.trend {
        MemoryUsageTrend::Measured {
            exhaustion: ExhaustionProjection::FullWithin(remaining),
            ..
        } if growth.filling_severity() >= Severity::Warning => Some(remaining),
        MemoryUsageTrend::Measuring | MemoryUsageTrend::Measured { .. } => None,
    }
}

fn memory_growth_alert<Message>(growth: &MemoryGrowth, locale: Locale) -> NodeAlert<Message> {
    NodeAlert::new(
        growth.filling_severity(),
        SeverityToast::new(Severity::Warning, "RAM filling fast")
            .with_body(growth_toast_body(growth, locale)),
    )
    .limited_by(Crossing::Below, &growth.filling_limits, |remaining| {
        format!("{} until full", duration_text(*remaining, locale))
    })
}

fn growth_toast_body(growth: &MemoryGrowth, locale: Locale) -> ToastBody {
    let exhaustion_indicator = near_exhaustion(growth)
        .map(|remaining| ("Full in".to_owned(), duration_text(remaining, locale)));
    let body_rows: Vec<(String, String)> = exhaustion_indicator
        .into_iter()
        .chain(
            growth
                .changing_processes
                .iter()
                .filter(|process| process.change_rate.is_sign_positive())
                .map(|process| {
                    (
                        process.name.clone(),
                        Quantity::size_change_per_minute(process.change_rate)
                            .localized_text(locale),
                    )
                }),
        )
        .collect();
    if body_rows.is_empty() {
        return ToastBody::Bodiless;
    }
    ToastBody::from(definition_list(body_rows))
}

fn memory_growth_section(
    growth: &MemoryGrowth,
    trend_window: Duration,
    locale: Locale,
) -> SectionBody {
    SectionBody::from(dictionary_table(
        once(LabeledValue::new(
            format!("Total, last {}", duration_text(trend_window, locale)),
            usage_trend_cell(growth.trend),
        ))
        .chain(
            near_exhaustion(growth)
                .map(|remaining| LabeledValue::new("Full in", ValueCell::duration(remaining))),
        ),
    ))
}

pub struct MemoryGrowthTrend {
    pub state: ChildState,
    pub growth: LatestSourceValue<MemoryGrowthSource>,
    pub sections: BTreeMap<MemoryGrowthSection, SectionNode<MemoryGrowthTrend>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MemoryGrowthSection {
    Trend,
    ChangingProcesses,
}

impl Default for MemoryGrowthTrend {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            growth: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    MemoryGrowthSection::Trend,
                    SectionNode::<MemoryGrowthTrend>::listed(
                        MemoryGrowthSource::NAME,
                        MemoryGrowthTrend::trend_section,
                    ),
                ),
                (
                    MemoryGrowthSection::ChangingProcesses,
                    SectionNode::<MemoryGrowthTrend>::listed(
                        "Changing fastest",
                        MemoryGrowthTrend::changing_processes_section,
                    ),
                ),
            ]),
        }
    }
}

impl Display for MemoryGrowthTrend {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MemoryGrowthSource::NAME)
    }
}

impl MemoryGrowthTrend {
    fn trend_section(&self, _input: MemoryInput<'_>, config: &Config, _clock: Clock) -> Section {
        self.growth.section(|growth| {
            memory_growth_section(
                growth,
                config.panel_menus.hardware.memory.ram_growth.trend_window,
                config.calendar.locale,
            )
        })
    }

    fn changing_processes_section(
        &self,
        _input: MemoryInput<'_>,
        config: &Config,
        _clock: Clock,
    ) -> Section {
        let trend_window = config.panel_menus.hardware.memory.ram_growth.trend_window;
        self.growth.section(|growth| {
            if growth.changing_processes.is_empty() {
                return SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph("no process is changing".into()),
                };
            }
            SectionBody {
                caption: Caption::Captioned(format!(
                    "Over the last {}.",
                    duration_text(trend_window, config.calendar.locale)
                )),
                content: SectionContent::Table(headed_table(
                    [
                        ColumnHeading::titled("Resident"),
                        ColumnHeading::titled("Change"),
                    ],
                    growth.changing_processes.iter().map(|process| {
                        TableRecord::with_cells(
                            process.name.clone(),
                            [
                                Quantity::size(process.resident).into(),
                                Quantity::size_change_per_minute(process.change_rate).into(),
                            ],
                        )
                    }),
                )),
            }
        })
    }
}

impl Index<MemoryGrowthSection> for MemoryGrowthTrend {
    type Output = SectionNode<MemoryGrowthTrend>;

    fn index(&self, section: MemoryGrowthSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for MemoryGrowthTrend {
    type ChildKey = MemoryGrowthSection;
    type Child = SectionNode<MemoryGrowthTrend>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MemoryInput<'parent>;
    type Message = MemoryIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = MemoryGrowthSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MemoryBoardGroup> for MemoryGrowthTrend {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::TrendUp(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: MemoryInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, MemoryIndicatorMessage> {
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(StatusLook::default(), clock);
        self.node_glyph()
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        _input: MemoryInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, MemoryIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.growth).view(config, |growth| {
            panel_figures(
                &config.theme.font,
                usage_trend_text(growth.trend, config.calendar.locale),
            )
            .into()
        }))
    }

    fn update(
        &mut self,
        message: MemoryIndicatorMessage,
        input: MemoryInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<MemoryIndicatorMessage>> {
        let MemoryIndicatorMessage::Growth(delivery) = message else {
            return NodeAction::None;
        };
        self.growth.receive(delivery, clock);
        match self.growth.get() {
            Some(growth) => self.state.raised(
                memory_growth_alert(growth, config.calendar.locale),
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
        _input: MemoryInput<'_>,
        liveness: Liveness,
        config: &Config,
    ) -> Subscription<MemoryIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(MemoryGrowthSource {
                trend_config: config.panel_menus.hardware.memory.ram_growth.clone(),
            })
            .map(MemoryIndicatorMessage::Growth),
        }
    }
}
