use std::{borrow::Cow, iter::once};

use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::IndicatorKey,
    indicator_group_identity::IndicatorGroupIdentity,
    notification_toasts::ongoing_toast::{
        IndicatorAlerts, OngoingToast, OngoingToastActionButton, StateToast,
    },
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::ai_usage_spend::usage_quota::Quota;
use sottomano_toml_config::severity::Severity;

use crate::group_indicators::{
    indicator_group_content::GroupToastRequests,
    indicator_group_interaction::IndicatorGroupInteraction, panel_node::NodeAlerts,
};

pub struct IndicatorAlert {
    pub(crate) name: Cow<'static, str>,
    pub(crate) status_look: StatusLook,
    pub(crate) alerts: IndicatorAlerts,
    pub(crate) action_buttons: Vec<OngoingToastActionButton<IndicatorGroupInteraction>>,
    pub(crate) ongoing_toasts: Vec<OngoingToast<IndicatorGroupInteraction>>,
}

impl IndicatorAlert {
    #[must_use]
    pub fn new(name: impl Into<Cow<'static, str>>, status_look: StatusLook) -> Self {
        Self {
            name: name.into(),
            status_look,
            alerts: IndicatorAlerts::default(),
            action_buttons: Vec::new(),
            ongoing_toasts: Vec::new(),
        }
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
    pub fn with_state_toast(self, state_toast: impl Into<StateToast>) -> Self {
        Self {
            alerts: IndicatorAlerts {
                state_toast: state_toast.into(),
                ..self.alerts
            },
            ..self
        }
    }

    #[must_use]
    pub fn with_quota_windows(self, quota_windows: Vec<Quota>) -> Self {
        Self {
            alerts: IndicatorAlerts {
                quota_windows,
                ..self.alerts
            },
            ..self
        }
    }

    #[must_use]
    pub fn with_action_buttons<Interaction: Into<IndicatorGroupInteraction>>(
        self,
        buttons: impl IntoIterator<Item = OngoingToastActionButton<Interaction>>,
    ) -> Self {
        Self {
            action_buttons: buttons
                .into_iter()
                .map(|button| button.map_message(Into::into))
                .collect(),
            ..self
        }
    }

    #[must_use]
    pub fn with_ongoing_toasts<Interaction: Into<IndicatorGroupInteraction>>(
        self,
        ongoing_toasts: impl IntoIterator<Item = OngoingToast<Interaction>>,
    ) -> Self {
        Self {
            ongoing_toasts: ongoing_toasts
                .into_iter()
                .map(|ongoing_toast| ongoing_toast.map_messages(Into::into))
                .collect(),
            ..self
        }
    }

    #[must_use]
    pub fn severity(&self) -> Severity {
        declared_severity(self.status_look, &self.ongoing_toasts)
    }

    #[must_use]
    pub fn node_alerts(
        &self,
        group: IndicatorGroupIdentity,
        on_body_clicked: impl Into<IndicatorGroupInteraction>,
        locale: Locale,
        clock: Clock,
    ) -> NodeAlerts {
        NodeAlerts {
            severity: self.severity(),
            toasts: declared_toast_requests(
                &DeclaredToasts {
                    name: &self.name,
                    status_look: self.status_look,
                    alerts: &self.alerts,
                    action_buttons: &self.action_buttons,
                    ongoing_toasts: &self.ongoing_toasts,
                },
                IndicatorKey {
                    group,
                    name: self.name.clone(),
                },
                on_body_clicked.into(),
                locale,
                clock,
            ),
            panel_raises: Vec::new(),
        }
    }
}

pub(crate) struct DeclaredToasts<'alert> {
    pub(crate) name: &'alert Cow<'static, str>,
    pub(crate) status_look: StatusLook,
    pub(crate) alerts: &'alert IndicatorAlerts,
    pub(crate) action_buttons: &'alert [OngoingToastActionButton<IndicatorGroupInteraction>],
    pub(crate) ongoing_toasts: &'alert [OngoingToast<IndicatorGroupInteraction>],
}

pub(crate) fn declared_severity(
    status_look: StatusLook,
    ongoing_toasts: &[OngoingToast<IndicatorGroupInteraction>],
) -> Severity {
    once(status_look.severity)
        .chain(ongoing_toasts.iter().map(|toast| toast.severity))
        .fold(Severity::Normal, Ord::max)
}

pub(crate) fn declared_toast_requests(
    declared: &DeclaredToasts<'_>,
    indicator: IndicatorKey,
    on_body_clicked: IndicatorGroupInteraction,
    locale: Locale,
    clock: Clock,
) -> GroupToastRequests {
    let state_toast = OngoingToast::indicator_state_alert(
        declared.name.clone(),
        indicator.clone(),
        declared.status_look,
        &declared.alerts.state_toast,
        on_body_clicked.clone(),
        clock,
    )
    .map(|alert| {
        declared
            .action_buttons
            .iter()
            .cloned()
            .fold(alert, OngoingToast::with_action_button)
    });
    let quota_toast = OngoingToast::quota_pace_alert(
        declared.name.clone(),
        indicator.clone(),
        &declared.alerts.quota_windows,
        on_body_clicked.clone(),
        locale,
        clock,
    );
    GroupToastRequests {
        ongoing_toasts: state_toast
            .into_iter()
            .chain(quota_toast)
            .chain(declared.ongoing_toasts.iter().cloned())
            .collect(),
        changes: declared
            .alerts
            .change
            .toast_request(indicator, on_body_clicked)
            .into_iter()
            .collect(),
    }
}
