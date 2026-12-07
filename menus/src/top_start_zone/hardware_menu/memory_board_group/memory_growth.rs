use std::time::Duration;

use chrono::Locale;
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_durations::duration_text, localized_quantities::Quantity},
    notification_toasts::{
        ongoing_toast::{SeverityToast, ToastBody},
        toast_body::definition_list,
    },
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
    cpu_memory_compute::memory_growth_trend::{
        ExhaustionProjection, GrowingMemoryProcess, MemoryGrowth, MemoryUsageTrend,
    },
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity},
};

use crate::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        HoverCarded, IndicatorState, Liveness, NodeAction, NodeCard, NodePlace, NodeStateMessage,
        NodeValue, PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

fn growth_rate_text(growth_per_minute: bytesize::ByteSize, locale: Locale) -> String {
    format!(
        "+{}/min",
        Quantity::size(growth_per_minute).localized_text(locale)
    )
}

fn near_exhaustion(growth: &MemoryGrowth) -> Option<Duration> {
    match growth.trend {
        MemoryUsageTrend::Rising {
            exhaustion: ExhaustionProjection::FullWithin(remaining),
            ..
        } if growth.filling_severity() >= Severity::Warning => Some(remaining),
        MemoryUsageTrend::Steady | MemoryUsageTrend::Rising { .. } => None,
    }
}

fn growing_process_row(process: &GrowingMemoryProcess, locale: Locale) -> (String, String) {
    (
        process.name.clone(),
        growth_rate_text(process.growth_per_minute, locale),
    )
}

fn memory_growth_alert<Message>(growth: &MemoryGrowth, locale: Locale) -> NodeAlert<Message> {
    NodeAlert::from(growth.filling_severity())
        .limited_by(Crossing::Below, &growth.filling_limits, |remaining| {
            format!("{} until full", duration_text(*remaining, locale))
        })
        .with_state_toast(
            SeverityToast::new(Severity::Warning, "RAM filling fast")
                .with_body(growth_toast_body(growth, locale)),
        )
}

fn growth_toast_body(growth: &MemoryGrowth, locale: Locale) -> ToastBody {
    let exhaustion_indicator = near_exhaustion(growth)
        .map(|remaining| ("Full in".to_owned(), duration_text(remaining, locale)));
    let body_rows: Vec<(String, String)> = exhaustion_indicator
        .into_iter()
        .chain(
            growth
                .growing_processes
                .iter()
                .map(|process| growing_process_row(process, locale)),
        )
        .collect();
    if body_rows.is_empty() {
        return ToastBody::Bodiless;
    }
    ToastBody::from(definition_list(body_rows))
}

fn memory_growth_hover_card(growth: &MemoryGrowth) -> Vec<Section> {
    let trend_rows = [LabeledValue::new(
        "Growth per minute",
        match growth.trend {
            MemoryUsageTrend::Steady => ValueCell::from("steady".to_owned()),
            MemoryUsageTrend::Rising {
                used_per_minute, ..
            } => Quantity::size(used_per_minute).into(),
        },
    )]
    .into_iter()
    .chain(
        near_exhaustion(growth)
            .map(|remaining| LabeledValue::new("Full in", ValueCell::duration(remaining))),
    );
    let process_rows = growth.growing_processes.iter().map(|process| {
        LabeledValue::new(
            process.name.clone(),
            Quantity::size(process.growth_per_minute),
        )
    });
    [Section::new("Trend", dictionary_table(trend_rows))]
        .into_iter()
        .chain((!growth.growing_processes.is_empty()).then(|| {
            Section::new(
                "Growing fastest, per minute",
                dictionary_table(process_rows),
            )
        }))
        .collect()
}

pub struct MemoryGrowthTrend {
    pub growth: SubscribedSnapshot<MemoryGrowth>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum MemoryGrowthMessage {
    Growth(SnapshotFetch<MemoryGrowth>),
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
            panel_text(
                &config.theme.font,
                match growth.trend {
                    MemoryUsageTrend::Steady => "steady".to_owned(),
                    MemoryUsageTrend::Rising {
                        used_per_minute, ..
                    } => growth_rate_text(used_per_minute, config.calendar.locale),
                },
            )
            .into()
        })
    }
}

impl PanelNode for MemoryGrowthTrend {
    type Message = MemoryGrowthMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        place: NodePlace,
    ) -> Element<'node, MemoryGrowthMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, MemoryGrowthMessage> {
            IconGlyph::from(Phosphor::TrendUp(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config))
                .value(self.value_view(config))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: MemoryGrowthMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MemoryGrowthMessage> {
        match message {
            MemoryGrowthMessage::Growth(delivery) => {
                self.growth.receive(delivery, clock);
                let Some(growth) = self.growth.get() else {
                    return NodeAction::None;
                };
                self.state.raised(
                    memory_growth_alert(growth, config.calendar.locale),
                    &self.name(),
                    config,
                    clock,
                )
            }
            MemoryGrowthMessage::State(message) => self.state.update(message),
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<MemoryGrowthMessage> {
        match self.state.liveness() {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Pinned | Liveness::Watched => {
                snapshot_subscription::<MemoryGrowth>(
                    config
                        .panel_menus
                        .hardware
                        .memory_board
                        .growth_trend
                        .clone(),
                )
                .map(MemoryGrowthMessage::Growth)
            }
        }
    }
}

impl HoverCarded for MemoryGrowthTrend {
    type CardInput<'input> = NodePlace;

    fn name(&self) -> NodeName {
        NodeName::fixed(MemoryGrowth::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let sections = { self.growth.sections_described_by(memory_growth_hover_card) };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
