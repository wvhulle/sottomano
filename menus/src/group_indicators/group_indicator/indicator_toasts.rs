use std::rc::Rc;

use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{PressAction, hover_card_body::Section},
    indicator_group_identity::IndicatorGroupIdentity,
    notification_toasts::ongoing_toast::{OngoingToast, OngoingToastActionButton},
    shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::severity::Severity;

use super::{DescribeCard, GroupIndicator, SharedCard};
use crate::{
    group_indicators::{
        indicator_alert::{
            DeclaredToasts, IndicatorAlert, declared_severity, declared_toast_requests,
        },
        indicator_drawing::IndicatorFace,
        indicator_group_content::GroupToastRequests,
        indicator_group_interaction::IndicatorGroupInteraction,
    },
    group_menus::group_menu_state::AlertPromotion,
};

impl<'view> GroupIndicator<'view> {
    #[must_use]
    pub fn ongoing_toasts<Interaction: Into<IndicatorGroupInteraction>>(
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
    pub fn ongoing_toast_action_buttons<Interaction: Into<IndicatorGroupInteraction>>(
        self,
        buttons: impl IntoIterator<Item = OngoingToastActionButton<Interaction>>,
    ) -> Self {
        Self {
            ongoing_toast_action_buttons: buttons
                .into_iter()
                .map(|button| button.map_message(Into::into))
                .collect(),
            ..self
        }
    }

    #[must_use]
    pub fn with_hover_card(self, card: DescribeCard<'view>) -> Self {
        Self {
            card: Rc::from(card),
            ..self
        }
    }

    #[must_use]
    pub fn wrap_hover_card(
        self,
        wrap: impl FnOnce(SharedCard<'view>) -> DescribeCard<'view>,
    ) -> Self {
        Self {
            card: Rc::from(wrap(self.card)),
            ..self
        }
    }

    pub fn shown_status_look(&self) -> StatusLook {
        self.face.status_look
    }

    #[must_use]
    pub(crate) fn card_with_extra_actions(
        &self,
        clock: Clock,
        actions: Vec<PressAction>,
    ) -> Vec<Section> {
        (self.card)(clock)
            .into_iter()
            .chain(Section::press_actions(actions))
            .collect()
    }

    #[must_use]
    pub fn card_with_actions(&self, clock: Clock) -> Vec<Section> {
        (self.card)(clock)
            .into_iter()
            .chain(Section::press_actions(self.press_actions()))
            .collect()
    }

    pub(crate) fn toast_requests(
        &self,
        group: &IndicatorGroupIdentity,
        on_body_clicked: IndicatorGroupInteraction,
        locale: Locale,
        clock: Clock,
    ) -> GroupToastRequests {
        declared_toast_requests(
            &DeclaredToasts {
                name: &self.face.name,
                status_look: self.face.status_look,
                alerts: &self.alerts,
                action_buttons: &self.ongoing_toast_action_buttons,
                ongoing_toasts: &self.ongoing_toasts,
            },
            self.indicator_key(group),
            on_body_clicked,
            locale,
            clock,
        )
    }

    pub(crate) fn alert_severity(&self) -> Severity {
        declared_severity(self.face.status_look, &self.ongoing_toasts)
    }

    #[must_use]
    pub fn with_alert(self, alert: IndicatorAlert) -> Self {
        Self {
            face: IndicatorFace {
                name: alert.name,
                status_look: alert.status_look,
                ..self.face
            },
            alerts: alert.alerts,
            ongoing_toast_action_buttons: alert.action_buttons,
            ongoing_toasts: alert.ongoing_toasts,
            ..self
        }
    }

    pub(crate) fn alert_promotion(&self, promotion_severity: Severity) -> AlertPromotion {
        match self.alert_severity() {
            alert_severity @ (Severity::Warning | Severity::Critical)
                if alert_severity >= promotion_severity =>
            {
                AlertPromotion::Promoted
            }
            Severity::Quiet
            | Severity::Normal
            | Severity::Good
            | Severity::Warning
            | Severity::Critical => AlertPromotion::Unpromoted,
        }
    }
}
