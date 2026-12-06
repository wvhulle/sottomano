use std::{borrow::Cow, iter::once};

use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        IndicatorKey,
        hover_card_body::hover_card_source_delivery::{AlertLine, AlertReach, LimitLine},
    },
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupInstance},
    notification_toasts::ongoing_toast::{
        ChangeNotice, IndicatorAlerts, OngoingToast, OngoingToastActionButton, StateToast,
    },
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::ai_usage_spend::usage_quota::{
    CRITICAL_USED_PERCENT, FULL_PERCENT, Quota,
};
use sottomano_toml_config::severity::{Crossing, Severity, SeverityLimits};

use crate::group_indicators::{
    group_events::GroupToastRequests, indicator_group_interaction::IndicatorGroupInteraction,
    panel_node::NodeAlerts,
};

pub(crate) struct DeclaredToasts {
    pub(crate) limit_lines: Vec<LimitLine>,
    pub(crate) reach: AlertReach,
    pub(crate) alerts: IndicatorAlerts,
    pub(crate) action_buttons: Vec<OngoingToastActionButton<IndicatorGroupInteraction>>,
    pub(crate) ongoing_toasts: Vec<OngoingToast<IndicatorGroupInteraction>>,
}

impl Default for DeclaredToasts {
    fn default() -> Self {
        Self {
            limit_lines: Vec::new(),
            reach: AlertReach::WhileShownOrPinned,
            alerts: IndicatorAlerts::default(),
            action_buttons: Vec::new(),
            ongoing_toasts: Vec::new(),
        }
    }
}

impl DeclaredToasts {
    pub(crate) fn watch_quota_pace(&mut self, quota_windows: Vec<Quota>) {
        self.alerts.quota_windows = quota_windows;
        self.limit_lines.extend([
            LimitLine {
                severity: Severity::Warning,
                condition: format!("{} {FULL_PERCENT:.0} % projected at reset", Crossing::Above),
            },
            LimitLine {
                severity: Severity::Critical,
                condition: format!(
                    "{} {CRITICAL_USED_PERCENT:.0} % used while running out",
                    Crossing::Above
                ),
            },
            LimitLine {
                severity: Severity::Critical,
                condition: format!("{} {FULL_PERCENT:.0} % used", Crossing::AtOrAbove),
            },
        ]);
    }

    pub(crate) fn alert_lines(&self, name: &str) -> Vec<AlertLine> {
        let title = match &self.alerts.state_toast {
            StateToast::NotifyFromSeverity(severity_toast) => {
                severity_toast.summary_text.to_owned()
            }
            StateToast::NeverNotify if !self.limit_lines.is_empty() => name.to_owned(),
            StateToast::NeverNotify => return Vec::new(),
        };
        vec![AlertLine {
            title,
            limits: self.limit_lines.clone(),
            reach: self.reach,
        }]
    }

    pub(crate) fn severity(&self, status_look: StatusLook) -> Severity {
        once(status_look.severity)
            .chain(self.ongoing_toasts.iter().map(|toast| toast.severity))
            .fold(Severity::Normal, Ord::max)
    }

    pub(crate) fn toast_requests(
        &self,
        name: Cow<'static, str>,
        status_look: StatusLook,
        indicator: IndicatorKey,
        on_body_clicked: IndicatorGroupInteraction,
        locale: Locale,
        clock: Clock,
    ) -> GroupToastRequests {
        let state_toast = OngoingToast::indicator_state_alert(
            name.clone(),
            indicator.clone(),
            status_look,
            &self.alerts.state_toast,
            on_body_clicked.clone(),
            clock,
        )
        .map(|alert| {
            self.action_buttons
                .iter()
                .cloned()
                .fold(alert, OngoingToast::with_action_button)
        });
        let quota_toast = OngoingToast::quota_pace_alert(
            name,
            indicator.clone(),
            &self.alerts.quota_windows,
            on_body_clicked.clone(),
            locale,
            clock,
        );
        GroupToastRequests {
            ongoing_toasts: state_toast
                .into_iter()
                .chain(quota_toast)
                .chain(self.ongoing_toasts.iter().cloned())
                .collect(),
            changes: self
                .alerts
                .change
                .toast_request(indicator, on_body_clicked)
                .into_iter()
                .collect(),
        }
    }
}

pub struct IndicatorAlert {
    pub(crate) name: Cow<'static, str>,
    pub(crate) status_look: StatusLook,
    pub(crate) declared: DeclaredToasts,
}

impl IndicatorAlert {
    #[must_use]
    pub fn new(name: impl Into<Cow<'static, str>>, status_look: StatusLook) -> Self {
        Self {
            name: name.into(),
            status_look,
            declared: DeclaredToasts::default(),
        }
    }

    #[must_use]
    pub fn crossing<Measure: PartialOrd>(
        name: impl Into<Cow<'static, str>>,
        crossing: Crossing,
        measured: &Measure,
        limits: &SeverityLimits<Measure>,
        show: impl Fn(&Measure) -> String,
    ) -> Self {
        Self::of_severity(name, crossing.severity(measured, limits))
            .limited_by(crossing, limits, show)
    }

    #[must_use]
    pub fn noting_critical(mut self, note: &str) -> Self {
        self.declared
            .limit_lines
            .iter_mut()
            .filter(|limit_line| limit_line.severity == Severity::Critical)
            .for_each(|limit_line| {
                limit_line.condition = format!("{} {note}", limit_line.condition);
            });
        self
    }

    #[must_use]
    pub fn also_from_menu_handle(mut self) -> Self {
        self.declared.reach = AlertReach::AlsoFromMenuHandle;
        self
    }

    #[must_use]
    pub fn limited_by<Measure>(
        mut self,
        crossing: Crossing,
        limits: &SeverityLimits<Measure>,
        show: impl Fn(&Measure) -> String,
    ) -> Self {
        self.declared.limit_lines.extend([
            LimitLine {
                severity: Severity::Warning,
                condition: format!("{crossing} {}", show(&limits.warning)),
            },
            LimitLine {
                severity: Severity::Critical,
                condition: format!("{crossing} {}", show(&limits.critical)),
            },
        ]);
        self
    }

    #[must_use]
    pub fn warning_past<Measure>(
        mut self,
        crossing: Crossing,
        limit: &Measure,
        show: impl Fn(&Measure) -> String,
    ) -> Self {
        self.declared.limit_lines.push(LimitLine {
            severity: Severity::Warning,
            condition: format!("{crossing} {}", show(limit)),
        });
        self
    }

    #[must_use]
    pub fn critical_past<Measure>(
        mut self,
        crossing: Crossing,
        limit: &Measure,
        show: impl Fn(&Measure) -> String,
    ) -> Self {
        self.declared.limit_lines.push(LimitLine {
            severity: Severity::Critical,
            condition: format!("{crossing} {}", show(limit)),
        });
        self
    }

    #[must_use]
    pub fn of_severity(name: impl Into<Cow<'static, str>>, severity: Severity) -> Self {
        Self::new(
            name,
            StatusLook {
                severity,
                ..StatusLook::default()
            },
        )
    }

    #[must_use]
    pub fn with_change_notice(mut self, change: ChangeNotice) -> Self {
        self.declared.alerts.change = change;
        self
    }

    #[must_use]
    pub fn with_state_toast(mut self, state_toast: impl Into<StateToast>) -> Self {
        self.declared.alerts.state_toast = state_toast.into();
        self
    }

    #[must_use]
    pub fn with_quota_windows(mut self, quota_windows: Vec<Quota>) -> Self {
        self.declared.watch_quota_pace(quota_windows);
        self
    }

    #[must_use]
    pub fn with_action_buttons<Interaction: Into<IndicatorGroupInteraction>>(
        mut self,
        buttons: impl IntoIterator<Item = OngoingToastActionButton<Interaction>>,
    ) -> Self {
        self.declared.action_buttons = buttons
            .into_iter()
            .map(|button| button.map_message(Into::into))
            .collect();
        self
    }

    #[must_use]
    pub fn with_ongoing_toasts<Interaction: Into<IndicatorGroupInteraction>>(
        mut self,
        ongoing_toasts: impl IntoIterator<Item = OngoingToast<Interaction>>,
    ) -> Self {
        self.declared.ongoing_toasts = ongoing_toasts
            .into_iter()
            .map(|ongoing_toast| ongoing_toast.map_messages(Into::into))
            .collect();
        self
    }

    #[must_use]
    pub fn severity(&self) -> Severity {
        self.declared.severity(self.status_look)
    }

    #[must_use]
    pub fn node_alerts(
        &self,
        group: IndicatorGroupIdentity,
        locale: Locale,
        clock: Clock,
    ) -> NodeAlerts {
        let instance = group.instance.clone();
        NodeAlerts {
            severity: self.severity(),
            toasts: self.declared.toast_requests(
                self.name.clone(),
                self.status_look,
                IndicatorKey {
                    group: group.clone(),
                    name: self.name.clone(),
                },
                IndicatorGroupInteraction::expand_group(group),
                locale,
                clock,
            ),
            lines: self
                .declared
                .alert_lines(&self.name)
                .into_iter()
                .map(|line| match &instance {
                    IndicatorGroupInstance::Sole => line,
                    IndicatorGroupInstance::Durable(durable)
                    | IndicatorGroupInstance::Session { durable, .. } => AlertLine {
                        title: format!("{} · {durable}", line.title),
                        ..line
                    },
                })
                .collect(),
        }
    }
}
