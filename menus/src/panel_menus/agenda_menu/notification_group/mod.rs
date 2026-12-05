pub mod alert_sound_indicator;
mod do_not_disturb_indicator;
pub mod pending_notifications_indicator;

use iced::Task;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
};

use self::{
    alert_sound_indicator::{AlertSound, alert_sound_row},
    pending_notifications_indicator::NotificationStatus,
};
use crate::{
    group_indicators::indicator_group_content::{
        IndicatorGroupContent, IndicatorGroupExpansion, IndicatorGroupExpansionMessage,
        IndicatorListing,
    },
    panel_menus::agenda_menu::quiet_schedule_group::QuietScheduleGroup,
};

#[derive(Debug, Clone, Copy)]
pub enum NotificationGroupMessage {
    Expansion(IndicatorGroupExpansionMessage),
    ToggleSound,
    ToggleDoNotDisturb,
}

pub enum Action {
    Run(Task<NotificationGroupMessage>),
    ToggleAlertSound,
    ToggleDoNotDisturb,
}

#[derive(Default)]
pub struct NotificationGroup {
    expansion: IndicatorGroupExpansion,
}

impl NotificationGroup {
    pub fn collapse(&mut self) {
        self.expansion.collapse();
    }

    pub fn update(&mut self, message: NotificationGroupMessage) -> Action {
        match message {
            NotificationGroupMessage::Expansion(menu) => {
                self.expansion.update(menu);
                Action::Run(Task::none())
            }
            NotificationGroupMessage::ToggleSound => Action::ToggleAlertSound,
            NotificationGroupMessage::ToggleDoNotDisturb => Action::ToggleDoNotDisturb,
        }
    }

    pub fn group_content<'view>(
        &'view self,
        status: NotificationStatus,
        alert_sound: AlertSound,
        quiet_schedule: &'view QuietScheduleGroup,
    ) -> IndicatorGroupContent<'view> {
        let headline_indicator = status
            .indicator()
            .with_headline_glyph(Phosphor::Tray(Weight::Regular).into());
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::Notification,
            headline_indicator,
            &self.expansion,
            NotificationGroupMessage::Expansion,
            move || {
                IndicatorListing::Listed(Vec::from([
                    status.indicator(),
                    Self::do_not_disturb_row(status.quiet_phase, quiet_schedule),
                    alert_sound_row(alert_sound),
                ]))
            },
        )
    }
}
