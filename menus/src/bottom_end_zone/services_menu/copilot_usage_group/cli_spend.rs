use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use rust_decimal::Decimal;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    SnapshotSource,
    ai_usage_spend::{
        ccusage_cli_reports::UsageActivity, copilot_usage::CopilotCcusage, spend_money::usd,
        usage_quota::Quota,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    bottom_end_zone::services_menu::{
        spend_forecast_basis::MONTH_HEADING_FORMAT, spend_to_level::level_from_cost,
    },
    group_indicators::{
        indicator_alert::NodeAlert,
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
            NodeValue, PanelItem, PanelNode, Presence,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
};

pub fn copilot_ccusage_panel_visibility(ccusage: &CopilotCcusage) -> Presence {
    if ccusage.period.usage.activity() == UsageActivity::Active {
        Presence::Listed
    } else {
        Presence::Unlisted
    }
}

fn ccusage_severity(ccusage: &CopilotCcusage, clock: Clock) -> Severity {
    Quota::worst_severity(&ccusage.quotas(clock.utc()))
        .unwrap_or_else(|| level_from_cost(&ccusage.period.usage.cost))
}

pub fn copilot_ccusage_alert(
    ccusage: &CopilotCcusage,
    clock: Clock,
) -> NodeAlert<NodeStateMessage> {
    NodeAlert::from(ccusage_severity(ccusage, clock))
        .with_quota_windows(ccusage.quotas(clock.utc()))
}

pub fn copilot_ccusage_hover_card(ccusage: &CopilotCcusage) -> Vec<Section> {
    let usage = &ccusage.period.usage;
    vec![
        Section::new(
            "Subscription",
            dictionary_table(
                [
                    LabeledValue::new("Plan", "copilot-cli"),
                    LabeledValue::new("Source", "ccusage, local CLI session data"),
                ]
                .into_iter()
                .chain([LabeledValue::new(
                    "Monthly Budget",
                    Quantity::spend(usd(Decimal::from(ccusage.budget.monthly_limit_usd))),
                )]),
            ),
        ),
        Section::new(
            ccusage
                .period
                .span
                .since
                .format(MONTH_HEADING_FORMAT)
                .to_string(),
            dictionary_table([
                LabeledValue::new("Tokens", Quantity::count(usage.tokens)),
                LabeledValue::new("Cost", Quantity::spend(usage.cost)),
                LabeledValue::new("Models", usage.models.to_string()),
            ]),
        ),
    ]
}

pub struct CopilotCliSpend {
    pub state: IndicatorState,
}

impl CopilotCliSpend {}

impl PanelNode for CopilotCliSpend {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent SubscribedSnapshot<CopilotCcusage>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            cli: &'node SubscribedSnapshot<CopilotCcusage>,
            look: StatusLook,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(cli).view(config, |ccusage| {
                panel_text(
                    &config.theme.font,
                    if ccusage.period.usage.cost.is_positive() {
                        format!("{} cli", spend_text(&ccusage.period.usage.cost))
                    } else {
                        "cli".to_owned()
                    },
                )
                .style(look.text_style())
                .into()
            })
        }

        fn icon_view<'node>(config: &Config, look: StatusLook) -> Element<'node, NodeStateMessage> {
            status_glyph(
                Phosphor::TerminalWindow(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = StatusLook {
            severity: from_parent
                .get()
                .map_or(Severity::Normal, |ccusage| ccusage_severity(ccusage, clock)),
            ..StatusLook::default()
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, look))
                    .value(value_view(config, from_parent, look))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, look))
                .value(value_view(config, from_parent, look))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent, look),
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

impl CardedNode for CopilotCliSpend {
    fn name(&self) -> NodeName {
        NodeName::fixed(CopilotCcusage::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let cli = from_parent;
        let sections = { cli.sections_described_by(copilot_ccusage_hover_card) };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
