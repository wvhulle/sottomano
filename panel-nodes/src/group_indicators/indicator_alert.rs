use std::{borrow::Cow, iter::once};

use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        IndicatorKey,
        hover_card_body::hover_card_source_delivery::{AlertLine, AlertWatch, LimitLine},
    },
    notification_toasts::{
        ongoing_toast::{
            ChangeNotice, IndicatorAlerts, OngoingToast, OngoingToastActionButton, StateToast,
            ToastIndicatorControls, ToastPanelPin,
        },
        toast_requests::ToastRequests,
    },
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::ai_usage_spend::usage_quota::{
    CRITICAL_USED_PERCENT, FULL_PERCENT, Quota,
};
use sottomano_toml_config::severity::{Crossing, Severity, SeverityLimits};

pub struct DeclaredToasts<Message> {
    pub limit_lines: Vec<LimitLine>,
    pub alerts: IndicatorAlerts,
    pub action_buttons: Vec<OngoingToastActionButton<Message>>,
    pub ongoing_toasts: Vec<OngoingToast<Message>>,
}

impl<Message> Default for DeclaredToasts<Message> {
    fn default() -> Self {
        Self {
            limit_lines: Vec::new(),
            alerts: IndicatorAlerts::default(),
            action_buttons: Vec::new(),
            ongoing_toasts: Vec::new(),
        }
    }
}

pub struct ToastMessages<Message> {
    pub on_body_clicked: Message,
    pub panel_pin: ToastPanelPin,
}

impl<Message: Clone> DeclaredToasts<Message> {
    #[must_use]
    pub fn alert_lines(
        &self,
        name: &str,
        indicator: IndicatorKey,
        watch: AlertWatch,
    ) -> Vec<AlertLine> {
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
            watch,
            indicator,
        }]
    }

    pub fn severity(&self, status_look: StatusLook) -> Severity {
        once(status_look.severity)
            .chain(self.ongoing_toasts.iter().map(|toast| toast.severity))
            .fold(Severity::Normal, Ord::max)
    }

    pub fn toast_requests(
        &self,
        name: Cow<'static, str>,
        status_look: StatusLook,
        indicator: IndicatorKey,
        messages: ToastMessages<Message>,
        locale: Locale,
        clock: Clock,
    ) -> ToastRequests<Message> {
        let state_toast = OngoingToast::indicator_state_alert(
            name.clone(),
            indicator.clone(),
            status_look,
            &self.alerts.state_toast,
            messages.on_body_clicked.clone(),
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
            messages.on_body_clicked.clone(),
            locale,
            clock,
        );
        ToastRequests {
            ongoing_toasts: state_toast
                .into_iter()
                .chain(quota_toast)
                .chain(self.ongoing_toasts.iter().cloned())
                .map(|toast| {
                    toast.with_indicator_controls(ToastIndicatorControls::Controlled {
                        indicator: indicator.clone(),
                        panel_pin: messages.panel_pin,
                    })
                })
                .collect(),
            changes: self
                .alerts
                .change
                .toast_request(indicator, messages.on_body_clicked)
                .into_iter()
                .collect(),
        }
    }
}

pub struct NodeAlert<Message> {
    pub status_look: StatusLook,
    pub declared: DeclaredToasts<Message>,
}

impl<Message> Default for NodeAlert<Message> {
    fn default() -> Self {
        Self::from(StatusLook::default())
    }
}

impl<Message> From<StatusLook> for NodeAlert<Message> {
    fn from(status_look: StatusLook) -> Self {
        Self {
            status_look,
            declared: DeclaredToasts::default(),
        }
    }
}

impl<Message> From<Severity> for NodeAlert<Message> {
    fn from(severity: Severity) -> Self {
        Self::from(StatusLook {
            severity,
            ..StatusLook::default()
        })
    }
}

impl<Message> NodeAlert<Message> {
    #[must_use]
    pub fn crossing<Measure: PartialOrd>(
        crossing: Crossing,
        measured: &Measure,
        limits: &SeverityLimits<Measure>,
        show: impl Fn(&Measure) -> String,
    ) -> Self {
        Self::from(crossing.severity(measured, limits)).limited_by(crossing, limits, show)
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
        self.declared.alerts.quota_windows = quota_windows;
        self.declared.limit_lines.extend([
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
        self
    }

    #[must_use]
    pub fn with_action_buttons(
        mut self,
        buttons: impl IntoIterator<Item = OngoingToastActionButton<Message>>,
    ) -> Self {
        self.declared.action_buttons = buttons.into_iter().collect();
        self
    }

    #[must_use]
    pub fn with_ongoing_toasts(
        mut self,
        ongoing_toasts: impl IntoIterator<Item = OngoingToast<Message>>,
    ) -> Self {
        self.declared.ongoing_toasts = ongoing_toasts.into_iter().collect();
        self
    }
}
