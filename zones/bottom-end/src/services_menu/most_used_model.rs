use std::marker::PhantomData;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use rust_decimal::prelude::ToPrimitive;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table, headed_table,
            hover_card_source_delivery::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{
        amount_text::{percent_text, spend_text},
        localized_quantities::Quantity,
    },
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    SnapshotSource,
    ai_usage_spend::{
        model_spend_ranking::{ModelRanking, ModelSpend},
        spend_money::{Money, usd},
    },
};
use sottomano_toml_config::Config;
use uom::si::{f64::Ratio, ratio::ratio};

pub const MOST_USED_MODEL_NAME: &str = "Most used model";

pub const MOST_USED_SPEND_NAME: &str = "Most used model spend";

const LISTED_MODELS: usize = 6;

#[derive(Debug, Clone, Copy)]
pub struct RankedSpan<'ranking> {
    pub heading: &'static str,
    pub models: &'ranking ModelRanking,
}

#[derive(Debug, Clone, Copy)]
pub struct ModelSpendRanking<'ranking, const SPANS: usize> {
    source: &'static str,
    narrowest_to_widest: [RankedSpan<'ranking>; SPANS],
}

impl<'ranking, const SPANS: usize> ModelSpendRanking<'ranking, SPANS> {
    #[must_use]
    pub fn new(
        source: &'static str,
        narrowest_to_widest: [RankedSpan<'ranking>; SPANS],
    ) -> Option<Self> {
        let ranking = Self {
            source,
            narrowest_to_widest,
        };
        ranking.top()?;
        Some(ranking)
    }

    fn top(&self) -> Option<&ModelSpend> {
        self.narrowest_to_widest.last()?.models.model_spends.first()
    }

    fn ranked_models(&self) -> Vec<&str> {
        self.narrowest_to_widest
            .iter()
            .rev()
            .flat_map(|span| {
                span.models
                    .model_spends
                    .iter()
                    .map(|spend| spend.model.as_str())
            })
            .fold(Vec::new(), |mut ranked, model| {
                if !ranked.contains(&model) {
                    ranked.push(model);
                }
                ranked
            })
    }

    #[must_use]
    pub fn top_model_share(&self) -> SectionBody {
        let top = self
            .top()
            .map(|spend| spend.model.clone())
            .unwrap_or_default();
        let span_shares: Vec<LabeledValue> = self
            .narrowest_to_widest
            .iter()
            .filter_map(|span| {
                let cost = span.models.model_cost(&top).filter(Money::is_positive)?;
                let total = span.models.total();
                let share = (cost.amount() / total.amount()).to_f64()?;
                Some(LabeledValue::new(
                    span.heading,
                    format!(
                        "{cost} of {total}, {}",
                        percent_text(Ratio::new::<ratio>(share))
                    ),
                ))
            })
            .collect();
        if span_shares.is_empty() {
            return SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("no usage in these spans".into()),
            };
        }
        SectionBody {
            caption: Caption::Captioned(self.source.into()),
            content: SectionContent::Table(dictionary_table(span_shares)),
        }
    }
}

impl<const SPANS: usize> ModelSpendRanking<'_, SPANS> {
    fn span_cells(
        &self,
        included: impl Fn(&ModelSpend) -> bool,
        cell_quantity: &impl Fn(&[&ModelSpend]) -> Quantity,
    ) -> [ValueCell; SPANS] {
        self.narrowest_to_widest.map(|span| {
            let spends: Vec<&ModelSpend> = span
                .models
                .model_spends
                .iter()
                .filter(|spend| included(spend))
                .collect();
            ValueCell::from(cell_quantity(&spends))
        })
    }

    fn per_model_table(&self, cell_quantity: impl Fn(&[&ModelSpend]) -> Quantity) -> SectionBody {
        let ranked = self.ranked_models();
        let listed = &ranked[..ranked.len().min(LISTED_MODELS)];
        let other = TableRecord::with_cells(
            "other",
            self.span_cells(
                |spend| !listed.contains(&spend.model.as_str()),
                &cell_quantity,
            ),
        );
        SectionBody {
            caption: Caption::Captioned(self.source.into()),
            content: SectionContent::Table(headed_table(
                self.narrowest_to_widest
                    .map(|span| ColumnHeading::titled(span.heading)),
                listed
                    .iter()
                    .map(|model| {
                        TableRecord::with_cells(
                            *model,
                            self.span_cells(|spend| spend.model == *model, &cell_quantity),
                        )
                    })
                    .chain((ranked.len() > LISTED_MODELS).then_some(other)),
            )),
        }
    }

    #[must_use]
    pub fn token_table(&self) -> SectionBody {
        self.per_model_table(|spends| {
            Quantity::tokens(spends.iter().map(|spend| spend.tokens).sum())
        })
    }
}

impl<'ranking, const SPANS: usize> From<&ModelSpendRanking<'ranking, SPANS>> for SectionBody {
    fn from(model_spend_ranking: &ModelSpendRanking<'ranking, SPANS>) -> Self {
        model_spend_ranking.per_model_table(|spends| {
            Quantity::spend(usd(spends.iter().map(|spend| *spend.cost.amount()).sum()))
        })
    }
}

pub struct RankingRowFromParent<'parent, Source: SnapshotSource, const SPANS: usize> {
    pub ranking: ModelSpendRanking<'parent, SPANS>,
    pub source: &'parent SubscribedSnapshot<Source>,
}

impl<Source: SnapshotSource, const SPANS: usize> Clone for RankingRowFromParent<'_, Source, SPANS> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Source: SnapshotSource, const SPANS: usize> Copy for RankingRowFromParent<'_, Source, SPANS> {}

pub struct MostUsedModel<Source, const SPANS: usize> {
    pub state: IndicatorState,
    pub ranked_source: PhantomData<Source>,
}

impl<Source: SnapshotSource, const SPANS: usize> PanelNode for MostUsedModel<Source, SPANS> {
    type Message = NodeStateMessage;
    type FromParent<'parent> = RankingRowFromParent<'parent, Source, SPANS>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node, const SPANS: usize>(
            config: &'node Config,
            ranking: ModelSpendRanking<'node, SPANS>,
        ) -> Element<'node, NodeStateMessage> {
            match ranking.top() {
                Some(spend) => panel_text(&config.theme.font, spend.model.clone()).into(),
                None => Space::new().into(),
            }
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Sparkle(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, from_parent.ranking))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, from_parent.ranking))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent.ranking),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl<Source: SnapshotSource, const SPANS: usize> CardedNode for MostUsedModel<Source, SPANS> {
    fn name(&self) -> NodeName {
        NodeName::fixed(MOST_USED_MODEL_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([
            from_parent
                .source
                .section(|_| SectionBody::from(&from_parent.ranking)),
            Section {
                title: "Tokens",
                ..from_parent
                    .source
                    .section(|_| from_parent.ranking.token_table())
            },
        ])
    }
}

pub struct MostUsedSpend<Source, const SPANS: usize> {
    pub state: IndicatorState,
    pub ranked_source: PhantomData<Source>,
}

impl<Source: SnapshotSource, const SPANS: usize> PanelNode for MostUsedSpend<Source, SPANS> {
    type Message = NodeStateMessage;
    type FromParent<'parent> = RankingRowFromParent<'parent, Source, SPANS>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node, const SPANS: usize>(
            config: &'node Config,
            ranking: ModelSpendRanking<'node, SPANS>,
        ) -> Element<'node, NodeStateMessage> {
            match ranking.top() {
                Some(spend) => panel_text(&config.theme.font, spend_text(&spend.cost)).into(),
                None => Space::new().into(),
            }
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Coins(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, from_parent.ranking))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, from_parent.ranking))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent.ranking),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl<Source: SnapshotSource, const SPANS: usize> CardedNode for MostUsedSpend<Source, SPANS> {
    fn name(&self) -> NodeName {
        NodeName::fixed(MOST_USED_SPEND_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([from_parent
            .source
            .section(|_| from_parent.ranking.top_model_share())])
    }
}
