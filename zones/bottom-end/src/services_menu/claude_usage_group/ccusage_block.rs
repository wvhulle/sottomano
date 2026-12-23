use std::{iter::once, sync::Arc};

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        calendar_spend_forecast::SpendBudget,
        ccusage_cli_reports::active_block_report::BlockProjection,
        claude_usage::{ClaudeCcusageBlock, ClaudeCcusageBlockSource, ClaudeLocalLogs},
    },
};
use sottomano_toml_config::{Config, secrets::StoredSecret, severity::Severity};

use crate::services_menu::spend_to_level::level_from_cost;

pub(super) fn claude_local_logs(config: &Config, credentials: &StoredSecret) -> ClaudeLocalLogs {
    ClaudeLocalLogs {
        budget: SpendBudget {
            monthly_limit_usd: config.panel_menus.services.claude_usage.monthly_budget_usd,
        },
        credentials: credentials.clone(),
    }
}

fn block_presence(block: &ClaudeCcusageBlock) -> Presence {
    match block {
        ClaudeCcusageBlock::Active(_) => Presence::Listed,
        ClaudeCcusageBlock::NoActiveBlock => Presence::Unlisted,
    }
}

fn block_severity(block: &ClaudeCcusageBlock) -> Severity {
    match block {
        ClaudeCcusageBlock::Active(active) => level_from_cost(&active.cost),
        ClaudeCcusageBlock::NoActiveBlock => Severity::Normal,
    }
}

#[must_use]
pub fn claude_ccusage_block_section(block: &ClaudeCcusageBlock, clock: Clock) -> SectionBody {
    let ClaudeCcusageBlock::Active(active) = block else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no active 5-hour block".into()),
        };
    };
    let projection_rows = match active.projection {
        BlockProjection::Projected {
            cost_per_hour,
            token_rate,
            projected_cost,
            projected_tokens,
        } => vec![
            LabeledValue::new("Burn Rate", format!("{cost_per_hour}/h")),
            LabeledValue::new("Token Rate", Quantity::token_rate(token_rate)),
            LabeledValue::new("Projected Cost", Quantity::spend(projected_cost)),
            LabeledValue::new("Projected Tokens", Quantity::tokens(projected_tokens)),
        ],
        BlockProjection::Unprojected => Vec::new(),
    };
    SectionBody {
        caption: Caption::Captioned(
            "Estimated by ccusage from local Claude Code logs at API list prices.".into(),
        ),
        content: SectionContent::Table(dictionary_table(
            [
                LabeledValue::new("Cost", Quantity::spend(active.cost)),
                LabeledValue::new("Tokens", Quantity::tokens(active.tokens.total_tokens())),
            ]
            .into_iter()
            .chain(projection_rows)
            .chain(once(LabeledValue::new(
                "Ends In",
                ValueCell::duration(active.ends_at - clock.utc()),
            ))),
        )),
    }
}

pub struct CcusageBlockRow {
    pub block: LatestSourceValue<ClaudeCcusageBlockSource>,
    pub credentials: StoredSecret,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CcusageBlockMessage {
    Delivered(Result<Arc<ClaudeCcusageBlock>, <ClaudeCcusageBlockSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CcusageBlockMessage {
    fn from(message: NodeStateMessage) -> Self {
        CcusageBlockMessage::State(message)
    }
}

impl CcusageBlockRow {
    #[must_use]
    pub fn presence(&self) -> Presence {
        match NodeValue::from(&self.block) {
            NodeValue::Fresh(reading) | NodeValue::Stale(reading) => block_presence(reading),
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Valueless => Presence::Listed,
        }
    }

    fn status_look(&self, _clock: Clock) -> StatusLook {
        StatusLook {
            severity: self.block.get().map_or(Severity::Normal, block_severity),
            ..StatusLook::default()
        }
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        look: StatusLook,
    ) -> Element<'node, CcusageBlockMessage> {
        NodeValue::from(&self.block).view(config, |reading| match reading {
            ClaudeCcusageBlock::Active(active) => panel_figures(
                &config.theme.font,
                format!("{} block", spend_text(&active.cost)),
            )
            .style(look.text_style())
            .into(),
            ClaudeCcusageBlock::NoActiveBlock => Space::new().into(),
        })
    }
}

impl PanelNode for CcusageBlockRow {
    type Message = CcusageBlockMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CcusageBlockMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: StatusLook,
        ) -> Element<'node, CcusageBlockMessage> {
            status_glyph(
                Phosphor::Timer(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = self.status_look(clock);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, look))
                    .value(self.value_view(config, look))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, look))
                .value(self.value_view(config, look))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, look),
        }
    }

    fn update(
        &mut self,
        message: CcusageBlockMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CcusageBlockMessage> {
        match message {
            CcusageBlockMessage::Delivered(delivery) => {
                self.block.receive_pushed(delivery);
                let Some(reading) = self.block.get() else {
                    return NodeAction::None;
                };
                let alert = NodeAlert::from(block_severity(reading));
                self.state
                    .raised(&alert, &self.name(), config, clock, parent_state)
            }
            CcusageBlockMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<CcusageBlockMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => pushed_subscription(ClaudeCcusageBlockSource {
                logs: claude_local_logs(config, &self.credentials),
            })
            .map(CcusageBlockMessage::Delivered),
        }
    }
}

impl CardedNode for CcusageBlockRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(ClaudeCcusageBlockSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([self
            .block
            .section(|block| claude_ccusage_block_section(block, clock))])
    }
}
