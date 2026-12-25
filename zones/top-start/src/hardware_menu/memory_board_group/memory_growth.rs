use std::{iter::once, time::Duration};

use chrono::Locale;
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
            Caption, SectionBody, SectionContent, dictionary_table, headed_table,
            shown_hover_card::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_durations::duration_text, localized_quantities::Quantity},
    notification_toasts::{
        ongoing_toast::{SeverityToast, ToastBody},
        toast_body::definition_list,
    },
    shell_theme::{
        alert_recovery::ShownLook, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_figures,
    },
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
    pub growth: LatestSourceValue<MemoryGrowthSource>,
    pub state: ToastingState,
}

#[derive(Debug, Clone)]
pub enum MemoryGrowthMessage {
    Growth(Result<MemoryGrowth, <MemoryGrowthSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for MemoryGrowthMessage {
    fn from(message: NodeStateMessage) -> Self {
        MemoryGrowthMessage::State(message)
    }
}

impl MemoryGrowthTrend {
    fn value_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, MemoryGrowthMessage> {
        NodeValue::from(&self.growth).view(config, |growth| {
            panel_figures(
                &config.theme.font,
                usage_trend_text(growth.trend, config.calendar.locale),
            )
            .into()
        })
    }
}

impl PanelNode for MemoryGrowthTrend {
    type Message = MemoryGrowthMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, MemoryGrowthMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: ShownLook,
        ) -> Element<'node, MemoryGrowthMessage> {
            IconGlyph::from(Phosphor::TrendUp(Weight::Regular))
                .view(config.theme.font.icon_size_px, look.glyph_color())
        }

        let look = self
            .state
            .indicator
            .recovery
            .shown_look(StatusLook::default(), clock);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, look))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, look))
                .value(self.value_view(config))
                .view(&self.state.indicator, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: MemoryGrowthMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<MemoryGrowthMessage> {
        match message {
            MemoryGrowthMessage::Growth(delivery) => {
                self.growth.receive(delivery, clock);
                let Some(growth) = self.growth.get() else {
                    return NodeAction::None;
                };
                self.state.raised(
                    &memory_growth_alert(growth, config.calendar.locale),
                    &self.name(),
                    config,
                    clock,
                    parent_state,
                )
            }
            MemoryGrowthMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<MemoryGrowthMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(MemoryGrowthSource {
                trend_config: config.panel_menus.hardware.memory.ram_growth.clone(),
            })
            .map(MemoryGrowthMessage::Growth),
        }
    }
}

impl CardedNode for MemoryGrowthTrend {
    fn name(&self) -> NodeName {
        NodeName::fixed(MemoryGrowthSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let trend_window = config.panel_menus.hardware.memory.ram_growth.trend_window;
        let locale = config.calendar.locale;
        self.gestures(config, from_parent).hover_card([
            self.growth
                .section(|growth| memory_growth_section(growth, trend_window, locale)),
            self.growth.titled_section("Changing fastest", |growth| {
                if growth.changing_processes.is_empty() {
                    return SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph("no process is changing".into()),
                    };
                }
                SectionBody {
                    caption: Caption::Captioned(format!(
                        "Over the last {}.",
                        duration_text(trend_window, locale)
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
            }),
        ])
    }
}
