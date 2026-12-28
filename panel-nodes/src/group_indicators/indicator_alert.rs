use std::{borrow::Cow, iter::once};

use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        IndicatorKey,
        hover_card_body::shown_hover_card::{AlertLine, AlertWatch, LimitLine},
    },
    notification_toasts::{
        ongoing_toast::{ChangeNotice, OngoingToast, SeverityToast, StateToast, ToastActionButton},
        toast_requests::ToastRequests,
    },
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    ai_usage_spend::usage_quota::{CRITICAL_USED_PERCENT, FULL_PERCENT, Quota},
    desktop_notifications::spec_hints::SoundRequest,
};
use sottomano_toml_config::severity::{Crossing, Severity, SeverityLimits};

use super::node_tree::RecoveryHighlight;

pub enum ToastSource<Message> {
    State {
        toast: StateToast,
        action_buttons: Vec<ToastActionButton<Message>>,
    },
    Quota(Vec<Quota>),
    Change(ChangeNotice),
    Ongoing(Vec<OngoingToast<Message>>),
}

impl<Message> From<StateToast> for ToastSource<Message> {
    fn from(toast: StateToast) -> Self {
        ToastSource::State {
            toast,
            action_buttons: Vec::new(),
        }
    }
}

impl<Message> From<SeverityToast> for ToastSource<Message> {
    fn from(severity_toast: SeverityToast) -> Self {
        Self::from(StateToast::from(severity_toast))
    }
}

pub struct NodeAlert<Message> {
    pub status_look: StatusLook,
    pub toast_source: ToastSource<Message>,
    pub limit_lines: Vec<LimitLine>,
    pub recovery_highlight: RecoveryHighlight,
}

impl<Message: Clone> NodeAlert<Message> {
    #[must_use]
    pub fn alert_lines(
        &self,
        name: &str,
        indicator: IndicatorKey,
        watch: AlertWatch,
    ) -> Vec<AlertLine> {
        let (title, sound_request) = match &self.toast_source {
            ToastSource::State {
                toast: StateToast::NotifyFromSeverity(severity_toast),
                ..
            } => (
                severity_toast.summary_text.to_owned(),
                severity_toast.sound.clone(),
            ),
            ToastSource::State {
                toast: StateToast::NeverNotify,
                ..
            }
            | ToastSource::Quota(_)
            | ToastSource::Change(_)
            | ToastSource::Ongoing(_)
                if !self.limit_lines.is_empty() =>
            {
                (name.to_owned(), SoundRequest::Unspecified)
            }
            ToastSource::State { .. }
            | ToastSource::Quota(_)
            | ToastSource::Change(_)
            | ToastSource::Ongoing(_) => return Vec::new(),
        };
        vec![AlertLine {
            title,
            limits: self.limit_lines.clone(),
            sound_request,
            watch,
            indicator,
        }]
    }

    pub fn severity(&self) -> Severity {
        match &self.toast_source {
            ToastSource::Ongoing(ongoing_toasts) => once(self.status_look.severity)
                .chain(ongoing_toasts.iter().map(|toast| toast.severity))
                .fold(Severity::Normal, Ord::max),
            ToastSource::State { .. } | ToastSource::Quota(_) | ToastSource::Change(_) => {
                self.status_look.severity
            }
        }
    }

    pub fn toast_requests(
        &self,
        name: Cow<'static, str>,
        indicator: IndicatorKey,
        on_body_clicked: Message,
        locale: Locale,
        clock: Clock,
    ) -> ToastRequests<Message> {
        match &self.toast_source {
            ToastSource::State {
                toast,
                action_buttons,
            } => ToastRequests {
                ongoing_toasts: OngoingToast::indicator_state_alert(
                    name,
                    indicator,
                    self.status_look,
                    toast,
                    on_body_clicked,
                    clock,
                )
                .map(|alert| {
                    action_buttons
                        .iter()
                        .cloned()
                        .fold(alert, OngoingToast::with_action_button)
                })
                .into_iter()
                .collect(),
                ..ToastRequests::default()
            },
            ToastSource::Quota(quota_windows) => ToastRequests {
                ongoing_toasts: OngoingToast::quota_pace_alert(
                    name,
                    indicator,
                    quota_windows,
                    on_body_clicked,
                    locale,
                    clock,
                )
                .into_iter()
                .collect(),
                ..ToastRequests::default()
            },
            ToastSource::Change(change) => ToastRequests {
                changes: change
                    .toast_request(indicator, on_body_clicked)
                    .into_iter()
                    .collect(),
                ..ToastRequests::default()
            },
            ToastSource::Ongoing(ongoing_toasts) => ToastRequests {
                ongoing_toasts: ongoing_toasts.clone(),
                ..ToastRequests::default()
            },
        }
    }
}

impl<Message> NodeAlert<Message> {
    pub fn map<Lifted>(self, lift: impl Fn(Message) -> Lifted) -> NodeAlert<Lifted> {
        NodeAlert {
            status_look: self.status_look,
            toast_source: match self.toast_source {
                ToastSource::State {
                    toast,
                    action_buttons,
                } => ToastSource::State {
                    toast,
                    action_buttons: action_buttons
                        .into_iter()
                        .map(|button| button.map_message(&lift))
                        .collect(),
                },
                ToastSource::Quota(quota_windows) => ToastSource::Quota(quota_windows),
                ToastSource::Change(change) => ToastSource::Change(change),
                ToastSource::Ongoing(ongoing_toasts) => ToastSource::Ongoing(
                    ongoing_toasts
                        .into_iter()
                        .map(|toast| toast.map_messages(&lift))
                        .collect(),
                ),
            },
            limit_lines: self.limit_lines,
            recovery_highlight: self.recovery_highlight,
        }
    }

    #[must_use]
    pub fn new(
        status_look: impl Into<StatusLook>,
        toast_source: impl Into<ToastSource<Message>>,
    ) -> Self {
        Self {
            status_look: status_look.into(),
            toast_source: toast_source.into(),
            limit_lines: Vec::new(),
            recovery_highlight: RecoveryHighlight::default(),
        }
    }

    #[must_use]
    pub fn crossing<Measure: PartialOrd>(
        crossing: Crossing,
        measured: &Measure,
        limits: &SeverityLimits<Measure>,
        show: impl Fn(&Measure) -> String,
        toast_source: impl Into<ToastSource<Message>>,
    ) -> Self {
        Self::new(crossing.severity(measured, limits), toast_source)
            .limited_by(crossing, limits, show)
    }

    #[must_use]
    pub fn quota_pace(status_look: impl Into<StatusLook>, quota_windows: Vec<Quota>) -> Self {
        Self {
            limit_lines: vec![
                LimitLine {
                    severity: Severity::Warning,
                    condition: format!(
                        "{} {FULL_PERCENT:.0} % projected at reset",
                        Crossing::Above
                    ),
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
            ],
            ..Self::new(status_look, ToastSource::Quota(quota_windows))
        }
    }

    #[must_use]
    pub fn without_recovery_highlight(self) -> Self {
        Self {
            recovery_highlight: RecoveryHighlight::Unhighlighted,
            ..self
        }
    }

    #[must_use]
    pub fn noting_critical(mut self, note: &str) -> Self {
        self.limit_lines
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
        self.limit_lines.extend([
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
        self.limit_lines.push(LimitLine {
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
        self.limit_lines.push(LimitLine {
            severity: Severity::Critical,
            condition: format!("{crossing} {}", show(limit)),
        });
        self
    }
}
