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

#[derive(Default)]
pub(crate) struct DeclaredToasts {
    pub(crate) alerts: IndicatorAlerts,
    pub(crate) action_buttons: Vec<OngoingToastActionButton<IndicatorGroupInteraction>>,
    pub(crate) ongoing_toasts: Vec<OngoingToast<IndicatorGroupInteraction>>,
}

impl DeclaredToasts {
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
    pub fn with_state_toast(mut self, state_toast: impl Into<StateToast>) -> Self {
        self.declared.alerts.state_toast = state_toast.into();
        self
    }

    #[must_use]
    pub fn with_quota_windows(mut self, quota_windows: Vec<Quota>) -> Self {
        self.declared.alerts.quota_windows = quota_windows;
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
        }
    }
}
