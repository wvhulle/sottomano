use chrono::TimeDelta;
use rust_decimal::Decimal;
use rusty_money::iso;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    services_menu::{
        claude_usage_group::{ClaudeIndicatorMessage, ClaudeUsageMessage},
        menu_routing::ServicesMenuMessage,
    },
};
use sottomano_panel_menus::{
    panel_bars::bottom_bar::BottomBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::group_indicators::node_tree::{ChildEvent, KeyedChildEvent};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::claude_usage_indicators::ClaudeUsageKey,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::BottomEndMenuKey},
};
use sottomano_system_readings::ai_usage_spend::{
    calendar_spend_forecast::{CalendarSpan, SpendBudget},
    ccusage_cli_reports::{
        Period, RecentUsage, Usage,
        active_block_report::{BillingBlock, BlockProjection},
    },
    claude_usage::{
        ClaudeCcusageBlock, ClaudeCcusageModels, ClaudeCcusagePeriods, ClaudeUsageWindows,
        ExtraAllowance, ExtraSpend, ExtraStatus, ExtraUsage, ExtraUsageOffer, SubscriptionCoverage,
        WeeklyModelWindow, WindowUsage,
    },
    model_spend_ranking::{ModelRanking, ModelSpend},
    spend_money::{Money, usd},
    subscription_plan::SubscriptionPlan,
    token_quantities::{TokenCount, TokenRate, token_breakdown::TokenBreakdown},
};
use sottomano_toml_config::{Config, screen_edges::Position};
use uom::si::{f64::Ratio, ratio::percent};

use crate::{
    fixtures::sample,
    showcase_message::ShowcaseMessage,
    showcased_group::{MenuSeed, ShowcasedGroup},
};

fn services_message(message: ClaudeUsageMessage) -> PanelMenusMessage {
    PanelMenusMessage::Bottom(BottomBarMessage::End(BottomEndMessage::Services(
        ServicesMenuMessage::ClaudeUsage(message),
    )))
}

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: MenuPath::from(BottomEndMenuKey::Services),
        position: Position::Bottom,
        families: vec![IndicatorGroupFamily::ClaudeUsage],
        messages: [
            usage_windows_delivered(0, clock),
            indicator_delivered(
                ClaudeUsageKey::CcusagePeriods,
                ClaudeIndicatorMessage::CcusagePeriods(Ok(local_log_periods(clock))),
            ),
            indicator_delivered(
                ClaudeUsageKey::CcusageBlock,
                ClaudeIndicatorMessage::CcusageBlock(Ok(active_billing_block(clock))),
            ),
            ClaudeUsageMessage::Models(Ok(subscription_model_ranking())),
        ]
        .into_iter()
        .map(services_message)
        .collect(),
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}

pub fn live(clock: Clock) -> Vec<ShowcaseMessage> {
    let tick = sample(clock);
    vec![ShowcaseMessage::PanelMenus(services_message(
        usage_windows_delivered(tick, clock),
    ))]
}

fn indicator_delivered(key: ClaudeUsageKey, message: ClaudeIndicatorMessage) -> ClaudeUsageMessage {
    ClaudeUsageMessage::Indicator(KeyedChildEvent {
        key,
        event: ChildEvent::Node(message),
    })
}

fn usage_windows_delivered(tick: u32, clock: Clock) -> ClaudeUsageMessage {
    indicator_delivered(
        ClaudeUsageKey::UsageWindows,
        ClaudeIndicatorMessage::UsageWindows(Box::new(Ok(usage_windows(tick, clock)))),
    )
}

fn window(utilization_percent: f64, resets_in: TimeDelta, clock: Clock) -> WindowUsage {
    WindowUsage {
        utilization: Ratio::new::<percent>(utilization_percent),
        resets_at: Some(clock.utc() + resets_in),
    }
}

fn euro_cents(cents: u32) -> Money {
    Money::from_decimal(Decimal::new(i64::from(cents), 2), iso::EUR)
}

fn usage_windows(tick: u32, clock: Clock) -> ClaudeUsageWindows {
    let elapsed_ticks = f64::from(tick);
    let spent_cents = 1981 + 37 * tick;
    let limit_cents = 3000;
    ClaudeUsageWindows {
        plan: SubscriptionPlan::Named("Max".to_owned()),
        session: window(42.0 + 2.0 * elapsed_ticks, TimeDelta::minutes(95), clock),
        weekly: window(31.0 + 0.5 * elapsed_ticks, TimeDelta::days(3), clock),
        weekly_models: vec![WeeklyModelWindow {
            model_name: "Fable".to_owned(),
            window: window(12.0 + 0.5 * elapsed_ticks, TimeDelta::days(3), clock),
        }],
        extra: ExtraUsageOffer::Taken(ExtraUsage {
            status: ExtraStatus::Enabled,
            spent: ExtraSpend::Spent(euro_cents(spent_cents)),
            allowance: ExtraAllowance::Capped {
                monthly_limit: euro_cents(limit_cents),
                used_share: Ratio::new::<percent>(
                    f64::from(spent_cents) / f64::from(limit_cents) * 100.0,
                ),
            },
        }),
    }
}

const MONTHLY_BUDGET_USD: u32 = 200;
const OPUS_MODEL: &str = "claude-opus-4-5";
const SONNET_MODEL: &str = "claude-sonnet-4-5";
const HAIKU_MODEL: &str = "claude-haiku-4-5";

fn dollar_cents(cents: i64) -> Money {
    usd(Decimal::new(cents, 2))
}

fn model_spend(model: &str, cents: i64, token_total: u64) -> ModelSpend {
    ModelSpend {
        model: model.to_owned(),
        cost: dollar_cents(cents),
        tokens: TokenCount { token_total },
    }
}

fn token_breakdown(input: u64, output: u64, cache_write: u64, cache_read: u64) -> TokenBreakdown {
    TokenBreakdown {
        input_tokens: TokenCount { token_total: input },
        output_tokens: TokenCount {
            token_total: output,
        },
        cache_write_tokens: TokenCount {
            token_total: cache_write,
        },
        cache_read_tokens: TokenCount {
            token_total: cache_read,
        },
    }
}

fn logged_period(span: CalendarSpan, tokens: TokenBreakdown, models: ModelRanking) -> Period {
    Period {
        span,
        usage: Usage {
            tokens,
            cost: models.total(),
            models,
        },
    }
}

fn today_models() -> ModelRanking {
    [
        model_spend(OPUS_MODEL, 1_842, 4_210_000),
        model_spend(SONNET_MODEL, 391, 602_000),
    ]
    .into_iter()
    .collect()
}

fn week_models() -> ModelRanking {
    [
        model_spend(OPUS_MODEL, 6_920, 13_960_000),
        model_spend(SONNET_MODEL, 2_315, 3_180_000),
        model_spend(HAIKU_MODEL, 148, 250_000),
    ]
    .into_iter()
    .collect()
}

fn month_models() -> ModelRanking {
    [
        model_spend(OPUS_MODEL, 9_871, 20_715_000),
        model_spend(SONNET_MODEL, 3_604, 4_910_000),
        model_spend(HAIKU_MODEL, 262, 420_000),
    ]
    .into_iter()
    .collect()
}

fn local_log_periods(clock: Clock) -> ClaudeCcusagePeriods {
    let today = clock.local().date_naive();
    ClaudeCcusagePeriods {
        recent: RecentUsage {
            today: logged_period(
                CalendarSpan::day(today),
                token_breakdown(1_200, 38_400, 301_000, 4_471_400),
                today_models(),
            ),
            week: logged_period(
                CalendarSpan::week_containing(today),
                token_breakdown(4_300, 141_700, 1_087_000, 16_157_000),
                week_models(),
            ),
            month: logged_period(
                CalendarSpan::month_containing(today),
                token_breakdown(6_500, 212_500, 1_628_000, 24_198_000),
                month_models(),
            ),
        },
        budget: SpendBudget {
            monthly_limit_usd: MONTHLY_BUDGET_USD,
        },
    }
}

fn active_billing_block(clock: Clock) -> ClaudeCcusageBlock {
    ClaudeCcusageBlock::Active(BillingBlock {
        cost: dollar_cents(1_274),
        tokens: token_breakdown(870, 25_430, 199_000, 2_959_700),
        ends_at: clock.utc() + TimeDelta::minutes(95),
        projection: BlockProjection::Projected {
            cost_per_hour: dollar_cents(397),
            token_rate: TokenRate::per_minute(3_920.0),
            projected_cost: dollar_cents(1_903),
            projected_tokens: TokenCount {
                token_total: 4_757_500,
            },
        },
    })
}

fn subscription_model_ranking() -> ClaudeCcusageModels {
    ClaudeCcusageModels {
        subscription_coverage: SubscriptionCoverage::Covered,
        today: today_models(),
        week: week_models(),
        month: month_models(),
    }
}
