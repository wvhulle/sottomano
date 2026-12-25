use rust_decimal::Decimal;
use sottomano_system_readings::ai_usage_spend::spend_money::Money;
use sottomano_toml_config::{
    percentage::Percentage,
    severity::{Crossing, Severity, SeverityLimits},
};
use uom::si::f64::Ratio;

#[must_use]
pub fn level_from_used(used: Ratio, budget_used: SeverityLimits<Percentage>) -> Severity {
    Crossing::Above.severity(&used, &budget_used.converted())
}

#[must_use]
pub fn level_from_cost(cost: &Money) -> Severity {
    if *cost.amount() >= Decimal::from(20) {
        Severity::Critical
    } else if *cost.amount() >= Decimal::from(5) {
        Severity::Warning
    } else {
        Severity::Normal
    }
}

#[cfg(test)]
mod budget_limit_tests {
    use sottomano_toml_config::{
        percentage::Percentage,
        severity::{Severity, SeverityLimits},
    };
    use uom::si::f64::Ratio;

    use super::level_from_used;

    #[test]
    fn configured_limits_decide_the_level() {
        let half_used = Ratio::from(Percentage::known(50));
        let level_with = |warning, critical| {
            level_from_used(
                half_used,
                SeverityLimits {
                    warning: Percentage::known(warning),
                    critical: Percentage::known(critical),
                },
            )
        };
        assert_eq!(level_with(75, 90), Severity::Normal);
        assert_eq!(level_with(40, 90), Severity::Warning);
        assert_eq!(level_with(30, 40), Severity::Critical);
    }
}
