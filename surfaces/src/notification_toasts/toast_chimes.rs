use std::mem;

use iced::Task;
use sottomano_system_commands::desktop_notifications::{
    alert_sound_player,
    alert_sound_policy::{SoundChoice, ToastActions, ToastSlot, sound_choice},
};
use sottomano_system_readings::desktop_notifications::notification_data::{
    NotificationData, NotifyingAppName,
};
use sottomano_toml_config::toast_sound_palette::ToastSoundPalette;

use super::{
    NotificationLayer, ToastLayerHost,
    toast_lifecycle::{CardSettling, ToastPresence},
};
use crate::notification_toasts::{toast_identity::ToastId, toast_preferences::AlertSound};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chime {
    Awaiting {
        sound_choice: SoundChoice,
        program: String,
    },
    Rung,
}

#[must_use]
pub fn arrival_chime(
    data: &NotificationData,
    actions: ToastActions,
    toast_slot: ToastSlot,
    alert_sound: AlertSound,
    palette: &ToastSoundPalette,
) -> Chime {
    let program = match &data.app_name {
        NotifyingAppName::Named(app_name) => app_name.clone(),
        NotifyingAppName::Unnamed => "unnamed program".to_owned(),
    };
    match alert_sound {
        AlertSound::Audible => Chime::Awaiting {
            sound_choice: sound_choice(data, actions, toast_slot, palette),
            program,
        },
        AlertSound::Silent => Chime::Rung,
    }
}

pub(super) fn preview_sound<Routed: ToastLayerHost>(sound_choice: SoundChoice) -> Task<Routed> {
    Task::future(alert_sound_player::play(
        sound_choice,
        "sound preview".to_owned(),
    ))
    .discard()
}

pub(super) fn ring_chime<Routed: ToastLayerHost>(chime: Chime) -> Task<Routed> {
    match chime {
        Chime::Awaiting {
            sound_choice,
            program,
        } => Task::future(alert_sound_player::play(sound_choice, program)).discard(),
        Chime::Rung => Task::none(),
    }
}

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    pub(super) fn ring_settled_chime(&mut self, settled_toast: &ToastId) -> Task<Routed> {
        let awaiting_chimes: Vec<Task<Routed>> = self
            .live
            .iter_mut()
            .filter(|notification| {
                notification.id == *settled_toast && notification.presence == ToastPresence::Shown
            })
            .map(|notification| {
                notification.settling = CardSettling::Settled;
                ring_chime(mem::replace(&mut notification.chime, Chime::Rung))
            })
            .collect();
        Task::batch(awaiting_chimes)
    }
}
