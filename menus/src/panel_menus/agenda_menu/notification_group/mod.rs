use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_toml_config::Config;

use self::{
    alert_sound::sound_toggle, do_not_disturb::DoNotDisturb,
    pending_notifications::PendingNotifications,
};
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
    toggle_control::ToggleIndicator,
};

pub mod alert_sound;
mod do_not_disturb;
pub mod pending_notifications;

use iced::Task;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
};

use self::{alert_sound::AlertSound, pending_notifications::NotificationStatus};
use crate::panel_menus::agenda_menu::quiet_schedule_group::QuietScheduleGroup;

#[derive(Debug, Clone, Copy)]
pub enum NotificationGroupMessage {
    ToggleSound,
    ToggleDoNotDisturb,
}

pub enum Action {
    Run(Task<NotificationGroupMessage>),
    ToggleAlertSound,
    ToggleDoNotDisturb,
}

#[derive(Default)]
pub struct NotificationGroup {}

impl NotificationGroup {
    pub fn update(&mut self, message: NotificationGroupMessage) -> Action {
        match message {
            NotificationGroupMessage::ToggleSound => Action::ToggleAlertSound,
            NotificationGroupMessage::ToggleDoNotDisturb => Action::ToggleDoNotDisturb,
        }
    }
}

#[derive(Clone, Copy)]
pub struct NotificationPanel<'model> {
    pub status: NotificationStatus,
    pub alert_sound: AlertSound,
    pub quiet_schedule: &'model QuietScheduleGroup,
}

impl<'model> PanelNode<'model> for NotificationPanel<'model> {
    type Message = NotificationGroupMessage;
    type Interaction = NotificationGroupMessage;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Notification.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Tray(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        vec![
            ErasedIndicator(PendingNotifications {
                status: self.status,
            })
            .into(),
            ErasedIndicator(DoNotDisturb {
                quiet_phase: self.status.quiet_phase,
                quiet_schedule: self.quiet_schedule,
            })
            .into(),
            ErasedIndicator(ToggleIndicator {
                toggle: sound_toggle(self.alert_sound),
                interaction: NotificationGroupMessage::ToggleSound,
                card: Vec::new(),
            })
            .into(),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for NotificationPanel<'model> {
    type Headline = ErasedIndicator<PendingNotifications>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Notification)
    }

    fn headline(&self) -> ErasedIndicator<PendingNotifications> {
        ErasedIndicator(PendingNotifications {
            status: self.status,
        })
    }
}
