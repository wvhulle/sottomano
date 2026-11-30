use std::mem;

use iced::Task;
use sottomano_system_commands::desktop_notifications::{
    alert_sound_player,
    alert_sound_policy::{SoundChoice, ToastSlot, sound_choice},
};
use sottomano_system_readings::desktop_notifications::notification_data::NotificationData;

use super::{NotificationLayer, ToastLayerHost};
use crate::panel_menus::agenda_menu::notification_group::alert_sound_indicator::AlertSound;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chime {
    Awaiting(SoundChoice),
    Rung,
}

#[must_use]
pub fn arrival_chime(
    data: &NotificationData,
    toast_slot: ToastSlot,
    alert_sound: AlertSound,
) -> Chime {
    match alert_sound {
        AlertSound::Audible => Chime::Awaiting(sound_choice(data, toast_slot)),
        AlertSound::Silent => Chime::Rung,
    }
}

pub(super) fn ring_chime<Routed: ToastLayerHost>(chime: Chime, sound_theme: &str) -> Task<Routed> {
    match chime {
        Chime::Awaiting(sound_choice) => {
            Task::future(alert_sound_player::play(sound_choice, sound_theme)).discard()
        }
        Chime::Rung => Task::none(),
    }
}

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    pub(super) fn ring_settled_chimes(
        &mut self,
        settled_toast_ids: &[u32],
        sound_theme: &str,
    ) -> Task<Routed> {
        let awaiting_chimes: Vec<Task<Routed>> = self
            .live
            .iter_mut()
            .filter(|notification| settled_toast_ids.contains(&notification.data.id))
            .map(|notification| {
                ring_chime(
                    mem::replace(&mut notification.chime, Chime::Rung),
                    sound_theme,
                )
            })
            .collect();
        Task::batch(awaiting_chimes)
    }
}
