use std::{borrow::Cow, time::SystemTime};

use chrono::{DateTime, Local, Locale, Utc};
use maud::{Markup, html};
pub use sottomano_system_readings::desktop_notifications::notification_data::NotificationProgress;
use sottomano_system_readings::{
    ai_usage_spend::usage_quota::{Pace, Quota},
    desktop_notifications::{
        notification_data::{
            ActionTint, ExpireTimeout, NotifAction, NotificationBody, NotificationData,
            NotifyingAppName,
        },
        spec_hints::SoundRequest,
    },
};
use sottomano_toml_config::severity::Severity;

pub use crate::notification_toasts::{
    state_toast::{SeverityToast, StateToast},
    toast_body::ToastBody,
};
use crate::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::IndicatorKey,
    localized_text::{
        amount_text::percent_text, localized_durations::duration_text,
        localized_time::LocalizedTimeFormat,
    },
    notification_toasts::{
        announced_change::{AnnouncedChange, ChangeToastRequest},
        toast_body::definition_list,
    },
    shell_theme::indicator_state::IndicatorState,
};

#[must_use]
pub fn moment_text(at: DateTime<Utc>, now: DateTime<Utc>, locale: Locale) -> String {
    let local = at.with_timezone(&Local);
    let time_of_day = LocalizedTimeFormat::TimeOfDay.format(&local, locale);
    if local.date_naive() == now.with_timezone(&Local).date_naive() {
        time_of_day
    } else {
        format!(
            "{} {time_of_day}",
            LocalizedTimeFormat::Weekday.format(&local, locale)
        )
    }
}

fn quota_rows(quota: &Quota, now: DateTime<Utc>, locale: Locale) -> Markup {
    let pace_row = quota.pace().map(|pace| match pace {
        Pace::RunsOut { at } => ("Projected budget used up", moment_text(at, now, locale)),
        Pace::Lasts { at_reset } => ("Projected use at reset", percent_text(at_reset)),
        Pace::Exceeded => ("Budget used up", "already".to_owned()),
    });
    definition_list(
        [
            ("Budget used", percent_text(quota.used)),
            (
                "Time since period start",
                duration_text(now - quota.starts_at, locale),
            ),
            (
                "Period length",
                duration_text(quota.resets_at - quota.starts_at, locale),
            ),
        ]
        .into_iter()
        .chain(pace_row)
        .chain([("Period resets", moment_text(quota.resets_at, now, locale))]),
    )
}

fn quota_pace_body(quotas: &[Quota], now: DateTime<Utc>, locale: Locale) -> Markup {
    if let [single] = quotas {
        return quota_rows(single, now, locale);
    }
    html! {
        @for quota in quotas {
            b { (quota.label) }
            (quota_rows(quota, now, locale))
        }
    }
}

#[derive(Debug, Clone)]
pub struct OngoingToastActionButton<Message> {
    pub button_label: String,
    pub tint: ActionTint,
    pub on_button_pressed: Message,
}

impl<Message> OngoingToastActionButton<Message> {
    pub fn map_message<Lifted>(
        self,
        lift: impl Fn(Message) -> Lifted,
    ) -> OngoingToastActionButton<Lifted> {
        OngoingToastActionButton {
            button_label: self.button_label,
            tint: self.tint,
            on_button_pressed: lift(self.on_button_pressed),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OngoingKey {
    Sample(IndicatorKey),
    SampleDetail {
        indicator: IndicatorKey,
        detail: Cow<'static, str>,
    },
    ConfigFile,
}

#[derive(Debug, Clone)]
pub struct OngoingToast<Message> {
    pub widget_name: Cow<'static, str>,
    pub key: OngoingKey,
    pub severity: Severity,
    pub summary_text: Cow<'static, str>,
    pub body: ToastBody,
    pub progress: NotificationProgress,
    pub sound: SoundRequest,
    pub since: SystemTime,
    pub on_body_clicked: Message,
    pub action_buttons: Vec<OngoingToastActionButton<Message>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChangeNotice {
    Unannounced,
    Announced {
        change: AnnouncedChange,
        glyph: IconGlyph,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct IndicatorAlerts {
    pub state_toast: StateToast,
    pub change: ChangeNotice,
    pub quota_windows: Vec<Quota>,
}

impl Default for IndicatorAlerts {
    fn default() -> Self {
        Self {
            state_toast: StateToast::NeverNotify,
            change: ChangeNotice::Unannounced,
            quota_windows: Vec::new(),
        }
    }
}

#[must_use]
pub fn state_alert_severity(state: IndicatorState, state_toast: &StateToast) -> Option<Severity> {
    let StateToast::NotifyFromSeverity(severity_toast) = state_toast else {
        return None;
    };
    match state.severity() {
        alert_severity @ (Severity::Warning | Severity::Critical)
            if alert_severity >= severity_toast.minimum_severity =>
        {
            Some(alert_severity)
        }
        Severity::Quiet
        | Severity::Normal
        | Severity::Good
        | Severity::Warning
        | Severity::Critical => None,
    }
}

fn alerting_quota_severity(quota: &Quota) -> Option<Severity> {
    let severity = quota.severity();
    (severity >= Severity::Warning).then_some(severity)
}

pub fn quota_pace_alert_severity(quota_windows: &[Quota]) -> Option<Severity> {
    quota_windows
        .iter()
        .filter_map(alerting_quota_severity)
        .max()
}

pub struct RowNotice<'alerts, Message> {
    pub indicator: IndicatorKey,
    pub widget_name: Cow<'static, str>,
    pub state: IndicatorState,
    pub alerts: &'alerts IndicatorAlerts,
    pub on_body_clicked: Message,
}

impl<Message: Clone> RowNotice<'_, Message> {
    pub fn change_toast_request(&self) -> Option<ChangeToastRequest<Message>> {
        let ChangeNotice::Announced { change, glyph } = &self.alerts.change else {
            return None;
        };
        Some(ChangeToastRequest {
            indicator: self.indicator.clone(),
            glyph: *glyph,
            change: change.clone(),
            on_body_clicked: self.on_body_clicked.clone(),
        })
    }
}

impl<Message> OngoingToast<Message> {
    pub fn indicator_state_alert(sample: &RowNotice<'_, Message>, clock: Clock) -> Option<Self>
    where
        Message: Clone,
    {
        let severity = state_alert_severity(sample.state, &sample.alerts.state_toast)?;
        let StateToast::NotifyFromSeverity(severity_toast) = &sample.alerts.state_toast else {
            return None;
        };
        Some(
            Self::new(
                sample.widget_name.clone(),
                OngoingKey::Sample(sample.indicator.clone()),
                severity,
                Cow::Borrowed(severity_toast.summary_text),
                clock.wall,
                sample.on_body_clicked.clone(),
            )
            .with_body(severity_toast.body.clone())
            .with_progress(severity_toast.progress)
            .with_sound_request(severity_toast.sound.clone()),
        )
    }

    pub fn quota_pace_alert(
        sample: &RowNotice<'_, Message>,
        locale: Locale,
        clock: Clock,
    ) -> Option<Self>
    where
        Message: Clone,
    {
        let now = clock.utc();
        let alerting: Vec<Quota> = sample
            .alerts
            .quota_windows
            .iter()
            .filter(|quota| alerting_quota_severity(quota).is_some())
            .cloned()
            .collect();
        let worst = alerting.iter().max_by_key(|quota| quota.severity())?;
        let outlook = if worst.pace() == Some(Pace::Exceeded) {
            "exceeded"
        } else {
            "runs out before reset"
        };
        Some(
            Self::new(
                sample.widget_name.clone(),
                OngoingKey::Sample(sample.indicator.clone()),
                worst.severity(),
                Cow::Owned(format!("{} {outlook}", worst.label)),
                clock.wall,
                sample.on_body_clicked.clone(),
            )
            .with_body(quota_pace_body(&alerting, now, locale))
            .with_progress(NotificationProgress::Measured(worst.used)),
        )
    }

    pub fn map_messages<Lifted>(self, lift: impl Fn(Message) -> Lifted) -> OngoingToast<Lifted> {
        OngoingToast {
            widget_name: self.widget_name,
            key: self.key,
            severity: self.severity,
            summary_text: self.summary_text,
            body: self.body,
            progress: self.progress,
            sound: self.sound,
            since: self.since,
            on_body_clicked: lift(self.on_body_clicked),
            action_buttons: self
                .action_buttons
                .into_iter()
                .map(|button| button.map_message(&lift))
                .collect(),
        }
    }

    pub fn toast_notification_data(&self, toast_id: u32) -> NotificationData {
        NotificationData {
            body: NotificationBody::from(&self.body),
            progress: self.progress,
            actions: self
                .action_buttons
                .iter()
                .enumerate()
                .map(|(index, button)| NotifAction {
                    key: index.to_string(),
                    label: button.button_label.clone(),
                    tint: button.tint,
                })
                .collect(),
            severity: self.severity,
            sound_request: self.sound.clone(),
            expire_timeout: ExpireTimeout::Never,
            app_name: NotifyingAppName::Named(self.widget_name.to_string()),
            ..NotificationData::shell_notification(toast_id, self.summary_text.clone())
        }
    }
}

mod ongoing_toast_builder;
#[cfg(test)]
mod ongoing_toast_tests;
