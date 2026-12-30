use chrono::{DateTime, Utc};
use serde::Deserialize;
use uom::si::f64::Ratio;

use super::usage_windows::{WEEKLY_LENGTH, WindowUsage};
use crate::{
    ai_usage_spend::usage_quota::Quota,
    system_protocol_clients::http_json_client::deserialize_percent_ratio,
};

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum UsageLimit {
    Session,
    WeeklyAll,
    WeeklyScoped {
        #[serde(deserialize_with = "deserialize_percent_ratio")]
        percent: Ratio,
        resets_at: Option<DateTime<Utc>>,
        scope: LimitScope,
    },
}

#[derive(Deserialize)]
pub(super) struct LimitScope {
    model: LimitedModel,
}

#[derive(Deserialize)]
struct LimitedModel {
    display_name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WeeklyModelWindow {
    pub model_name: String,
    pub window: WindowUsage,
}

impl UsageLimit {
    pub(super) fn weekly_model_window(self) -> Option<WeeklyModelWindow> {
        match self {
            UsageLimit::Session | UsageLimit::WeeklyAll => None,
            UsageLimit::WeeklyScoped {
                percent,
                resets_at,
                scope,
            } => Some(WeeklyModelWindow {
                model_name: scope.model.display_name,
                window: WindowUsage {
                    utilization: percent,
                    resets_at,
                },
            }),
        }
    }
}

impl WeeklyModelWindow {
    #[must_use]
    pub fn quota(&self, now: DateTime<Utc>) -> Option<Quota> {
        self.window.quota(
            format!("Claude weekly {} limit", self.model_name),
            WEEKLY_LENGTH,
            now,
        )
    }
}

#[cfg(test)]
mod tests {
    use uom::si::ratio::percent;

    use super::*;

    const REPLY_LIMITS: &str = r#"[
        {
            "kind": "session",
            "group": "session",
            "percent": 4,
            "resets_at": "2026-12-30T20:10:00+00:00",
            "scope": null
        },
        {
            "kind": "weekly_all",
            "group": "weekly",
            "percent": 60,
            "resets_at": "2027-01-01T02:00:00+00:00",
            "scope": null
        },
        {
            "kind": "weekly_scoped",
            "group": "weekly",
            "percent": 99,
            "resets_at": "2027-01-01T02:00:00+00:00",
            "scope": {
                "model": { "id": null, "display_name": "Fable" },
                "surface": null
            },
            "scope_key": "fable"
        }
    ]"#;

    #[test]
    fn only_model_scoped_limits_become_model_windows() {
        let usage_limits: Vec<UsageLimit> = serde_json::from_str(REPLY_LIMITS).unwrap();
        let model_windows: Vec<WeeklyModelWindow> = usage_limits
            .into_iter()
            .filter_map(UsageLimit::weekly_model_window)
            .collect();
        assert_eq!(
            model_windows,
            [WeeklyModelWindow {
                model_name: "Fable".to_owned(),
                window: WindowUsage {
                    utilization: Ratio::new::<percent>(99.0),
                    resets_at: Some("2027-01-01T02:00:00Z".parse().unwrap()),
                },
            }]
        );
    }
}
