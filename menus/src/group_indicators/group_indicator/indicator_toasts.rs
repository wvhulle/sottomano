use std::rc::Rc;

use chrono::Locale;
use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        CardHeader, PressAction,
        hover_card_body::{
            Section,
            hover_card_source_delivery::{AlertLine, HoverCard},
        },
    },
    indicator_group_identity::IndicatorGroupIdentity,
    notification_toasts::ongoing_toast::{OngoingToast, OngoingToastActionButton},
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::SnapshotSource;
use sottomano_toml_config::{Config, severity::Severity};

use super::{DescribeCard, GroupIndicator};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert, indicator_drawing::IndicatorFace,
        indicator_group_content::GroupToastRequests,
        indicator_group_interaction::IndicatorGroupInteraction,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

impl<'view> GroupIndicator<'view> {
    #[must_use]
    pub fn ongoing_toasts<Interaction: Into<IndicatorGroupInteraction>>(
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
    pub fn ongoing_toast_action_buttons<Interaction: Into<IndicatorGroupInteraction>>(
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
    pub fn with_hover_card(self, card: DescribeCard<'view>) -> Self {
        Self {
            card: Rc::from(card),
            ..self
        }
    }

    #[must_use]
    pub fn with_section_source<Source: SnapshotSource>(
        self,
        source: impl Fn(&Config) -> Subscription<PanelMenusMessage> + 'view,
    ) -> Self {
        let earlier_sources = self.section_sources;
        Self {
            section_sources: Rc::new(move |source_name, config| {
                if source_name == Source::NAME {
                    source(config)
                } else {
                    earlier_sources(source_name, config)
                }
            }),
            ..self
        }
    }

    #[must_use]
    pub fn wrap_hover_card(self, wrap: impl Fn(Vec<Section>) -> Vec<Section> + 'view) -> Self {
        let inner_card = self.card;
        Self {
            card: Rc::new(move |clock| wrap(inner_card(clock))),
            ..self
        }
    }

    pub fn shown_status_look(&self) -> StatusLook {
        self.face.status_look
    }

    #[must_use]
    pub fn alert_lines(&self) -> Vec<AlertLine> {
        self.declared.alert_lines(&self.face.name)
    }

    #[must_use]
    pub fn hover_card(&self, clock: Clock, header: CardHeader) -> Option<HoverCard> {
        self.hover_card_with_gestures(clock, self.press_actions(), header)
    }

    #[must_use]
    pub(crate) fn hover_card_with_gestures(
        &self,
        clock: Clock,
        gestures: Vec<PressAction>,
        header: CardHeader,
    ) -> Option<HoverCard> {
        HoverCard::new((self.card)(clock), gestures, self.alert_lines(), header)
    }

    pub(crate) fn toast_requests(
        &self,
        group: &IndicatorGroupIdentity,
        on_body_clicked: IndicatorGroupInteraction,
        locale: Locale,
        clock: Clock,
    ) -> GroupToastRequests {
        self.declared.toast_requests(
            self.face.name.clone(),
            self.face.status_look,
            self.indicator_key(group),
            on_body_clicked,
            locale,
            clock,
        )
    }

    pub(crate) fn alert_severity(&self) -> Severity {
        self.declared.severity(self.face.status_look)
    }

    #[must_use]
    pub fn with_alert(self, alert: IndicatorAlert) -> Self {
        Self {
            face: IndicatorFace {
                name: alert.name,
                status_look: alert.status_look,
                ..self.face
            },
            declared: alert.declared,
            ..self
        }
    }
}
