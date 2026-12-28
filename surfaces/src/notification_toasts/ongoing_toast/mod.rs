use std::{borrow::Cow, time::SystemTime};

use chrono::{DateTime, Local, Locale, Utc};
use maud::{Markup, html};
pub use sottomano_system_readings::desktop_notifications::notification_data::NotificationProgress;
use sottomano_system_readings::{
    ai_usage_spend::usage_quota::{Pace, Quota},
    desktop_notifications::{
        notification_data::{
            ActionButtonTone, ExpireTimeout, NotifAction, NotificationBody, NotificationData,
            NotifyingAppName,
        },
        spec_hints::SoundRequest,
    },
    system_protocol_clients::bus_connection_lifecycle::MessageBus,
};
use sottomano_toml_config::severity::Severity;

pub use crate::notification_toasts::{
    state_toast::{SeverityToast, StateToast},
    toast_body::ToastBody,
};
use crate::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    localized_text::{
        amount_text::percent_text, localized_durations::duration_text,
        localized_time::LocalizedTimeFormat,
    },
    node_paths::IndicatorPath,
    notification_toasts::{
        announced_change::{AnnouncedChange, ChangeToastRequest},
        toast_body::definition_list,
    },
    shell_theme::status_look::StatusLook,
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
pub struct ToastActionButton<Message> {
    pub glyph: IconGlyph,
    pub button_label: String,
    pub tone: ActionButtonTone,
    pub on_button_pressed: Message,
}

impl<Message> ToastActionButton<Message> {
    pub fn map_message<Lifted>(
        self,
        lift: impl Fn(Message) -> Lifted,
    ) -> ToastActionButton<Lifted> {
        ToastActionButton {
            glyph: self.glyph,
            button_label: self.button_label,
            tone: self.tone,
            on_button_pressed: lift(self.on_button_pressed),
        }
    }
}

pub struct RoutedToastAction<Routed> {
    pub key: String,
    pub glyph: IconGlyph,
    pub on_pressed: Routed,
}

#[must_use]
pub fn offered_button_actions<Message>(buttons: &[ToastActionButton<Message>]) -> Vec<NotifAction> {
    buttons
        .iter()
        .enumerate()
        .map(|(position, button)| NotifAction {
            key: position.to_string(),
            label: button.button_label.clone(),
            tone: button.tone,
        })
        .collect()
}

pub fn routed_button_actions<Message, Routed>(
    buttons: Vec<ToastActionButton<Message>>,
    lift: impl Fn(Message) -> Routed,
) -> Vec<RoutedToastAction<Routed>> {
    buttons
        .into_iter()
        .enumerate()
        .map(|(position, button)| RoutedToastAction {
            key: position.to_string(),
            glyph: button.glyph,
            on_pressed: lift(button.on_button_pressed),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum OngoingKey {
    Sample(IndicatorPath),
    SampleDetail {
        indicator: IndicatorPath,
        detail: Cow<'static, str>,
    },
    ConfigFile,
    IconTheme,
    BusConnection(MessageBus),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastPanelPin {
    Pinned,
    Unpinned,
    Unpinnable,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ToastIndicatorControls {
    Uncontrolled,
    Controlled {
        indicator: IndicatorPath,
        panel_pin: ToastPanelPin,
    },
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
    pub action_buttons: Vec<ToastActionButton<Message>>,
    pub indicator_controls: ToastIndicatorControls,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChangeNotice {
    Unannounced,
    Announced {
        change: AnnouncedChange,
        glyph: IconGlyph,
    },
}

#[must_use]
pub fn state_alert_severity(state: StatusLook, state_toast: &StateToast) -> Option<Severity> {
    let StateToast::NotifyFromSeverity(severity_toast) = state_toast else {
        return None;
    };
    match state.severity {
        alert_severity @ (Severity::Warning | Severity::Critical)
            if alert_severity >= severity_toast.minimum_severity =>
        {
            Some(alert_severity)
        }
        Severity::Quiet | Severity::Normal | Severity::Warning | Severity::Critical => None,
    }
}

impl ChangeNotice {
    pub fn toast_request<Message>(
        &self,
        indicator: IndicatorPath,
        on_body_clicked: Message,
    ) -> Option<ChangeToastRequest<Message>> {
        let ChangeNotice::Announced { change, glyph } = self else {
            return None;
        };
        Some(ChangeToastRequest {
            indicator,
            glyph: *glyph,
            change: change.clone(),
            on_body_clicked,
        })
    }
}

impl<Message> OngoingToast<Message> {
    pub fn indicator_state_alert(
        widget_name: Cow<'static, str>,
        indicator: IndicatorPath,
        look: StatusLook,
        state_toast: &StateToast,
        on_body_clicked: Message,
        clock: Clock,
    ) -> Option<Self> {
        let severity = state_alert_severity(look, state_toast)?;
        let StateToast::NotifyFromSeverity(severity_toast) = state_toast else {
            return None;
        };
        Some(
            Self::new(
                widget_name,
                OngoingKey::Sample(indicator),
                severity,
                Cow::Borrowed(severity_toast.summary_text),
                clock.wall,
                on_body_clicked,
            )
            .with_body(severity_toast.body.clone())
            .with_progress(severity_toast.progress)
            .with_sound_request(severity_toast.sound.clone()),
        )
    }

    pub fn quota_pace_alert(
        widget_name: Cow<'static, str>,
        indicator: IndicatorPath,
        quota_windows: &[Quota],
        on_body_clicked: Message,
        locale: Locale,
        clock: Clock,
    ) -> Option<Self> {
        let now = clock.utc();
        let alerting: Vec<Quota> = quota_windows
            .iter()
            .filter(|quota| quota.severity() >= Severity::Warning)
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
                widget_name,
                OngoingKey::Sample(indicator),
                worst.severity(),
                Cow::Owned(format!("{} {outlook}", worst.label)),
                clock.wall,
                on_body_clicked,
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
            indicator_controls: self.indicator_controls,
        }
    }

    pub fn toast_notification_data(&self) -> NotificationData {
        NotificationData {
            body: NotificationBody::from(&self.body),
            progress: self.progress,
            actions: offered_button_actions(&self.action_buttons),
            severity: self.severity,
            sound_request: self.sound.clone(),
            expire_timeout: ExpireTimeout::Never,
            app_name: NotifyingAppName::Named(self.widget_name.to_string()),
            ..NotificationData::shell_notification(self.summary_text.clone())
        }
    }
}

mod ongoing_toast_builder;
