use std::collections::HashMap;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::AlertLine},
};
use sottomano_toml_config::severity::Severity;

use crate::{
    group_indicators::node_tree::AlertRecovery,
    group_menus::{
        group_menu_state::{GroupMenuTopic, family_topic},
        group_menu_view::TopicAlerts,
    },
};

pub struct RowAlertSummary {
    pub severity: Severity,
    pub recovery: AlertRecovery,
    pub lines: Vec<AlertLine>,
}

#[derive(Default)]
pub struct RowAlertSummaries {
    by_row: HashMap<IndicatorKey, RowAlertSummary>,
}

impl RowAlertSummaries {
    pub fn record(&mut self, key: IndicatorKey, summary: RowAlertSummary) {
        if summary.severity == Severity::Normal
            && summary.recovery == AlertRecovery::Untroubled
            && summary.lines.is_empty()
        {
            self.by_row.remove(&key);
        } else {
            self.by_row.insert(key, summary);
        }
    }

    #[must_use]
    pub fn topic(&self, topic: GroupMenuTopic, clock: Clock) -> TopicAlerts {
        let topic_rows = self
            .by_row
            .iter()
            .filter(|(key, _)| family_topic(key.group.family) == topic)
            .map(|(_, summary)| summary);
        TopicAlerts {
            severity: topic_rows
                .clone()
                .map(|summary| summary.recovery.shown_severity(summary.severity, clock))
                .fold(Severity::Normal, Ord::max),
            lines: topic_rows
                .flat_map(|summary| summary.lines.clone())
                .collect(),
        }
    }

    #[must_use]
    pub fn row_lines(&self, key: &IndicatorKey) -> Vec<AlertLine> {
        self.by_row
            .get(key)
            .map_or_else(Vec::new, |summary| summary.lines.clone())
    }
}

#[cfg(test)]
mod topic_severity_tests {
    use std::time::Duration;

    use sottomano_surfaces::{
        background_runtime::clock::Clock,
        hover_cards::IndicatorKey,
        indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    };
    use sottomano_toml_config::severity::Severity;

    use super::{RowAlertSummaries, RowAlertSummary};
    use crate::{
        group_indicators::node_tree::AlertRecovery, group_menus::group_menu_state::GroupMenuTopic,
    };

    const HIGHLIGHT_DURATION: Duration = Duration::from_secs(30);

    fn record_row(
        summaries: &mut RowAlertSummaries,
        name: &'static str,
        severity: Severity,
        recovery: AlertRecovery,
    ) {
        summaries.record(
            IndicatorKey {
                group: IndicatorGroupIdentity::sole(IndicatorGroupFamily::ClamavProtection),
                name: (&NodeName::fixed(name)).into(),
            },
            RowAlertSummary {
                severity,
                recovery,
                lines: Vec::new(),
            },
        );
    }

    #[test]
    fn a_recovered_row_colours_its_menu_until_the_deadline() {
        let clock = Clock::real();
        let mut summaries = RowAlertSummaries::default();
        record_row(
            &mut summaries,
            "Recovered row",
            Severity::Normal,
            AlertRecovery::Recovered {
                highlighted_until: clock.instant + HIGHLIGHT_DURATION,
            },
        );
        let topic_severity =
            |shown_at| summaries.topic(GroupMenuTopic::Services, shown_at).severity;
        assert_eq!(topic_severity(clock), Severity::Good);
        assert_eq!(
            topic_severity(clock.advanced(HIGHLIGHT_DURATION)),
            Severity::Normal
        );
    }

    #[test]
    fn a_problem_outranks_a_recovered_row() {
        let clock = Clock::real();
        let mut summaries = RowAlertSummaries::default();
        record_row(
            &mut summaries,
            "Recovered row",
            Severity::Normal,
            AlertRecovery::Recovered {
                highlighted_until: clock.instant + HIGHLIGHT_DURATION,
            },
        );
        record_row(
            &mut summaries,
            "Troubled row",
            Severity::Warning,
            AlertRecovery::Troubled,
        );
        assert_eq!(
            summaries.topic(GroupMenuTopic::Services, clock).severity,
            Severity::Warning
        );
    }
}
