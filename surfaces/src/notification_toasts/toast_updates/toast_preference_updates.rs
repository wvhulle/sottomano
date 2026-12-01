use iced::Task;
use sottomano_system_readings::desktop_windows_apps::window_edge_placement::Placement;
use sottomano_toml_config::Config;

use super::super::NotificationLayer;
use crate::{
    background_runtime::{background_work::logged_failure_task, sqlite_singleton_flag},
    notification_toasts::{
        NotificationSettings, ToastLayerHost,
        toast_messages::{NotificationMessage, ToastPreferenceMessage},
    },
};

impl NotificationSettings {
    pub fn load() -> Task<NotificationMessage> {
        let defaults = NotificationSettings::default();
        Task::batch([
            Task::perform(
                sqlite_singleton_flag::load(defaults.alert_sound),
                |alert_sound| {
                    NotificationMessage::Preference(ToastPreferenceMessage::AlertSoundLoaded(
                        alert_sound,
                    ))
                },
            ),
            Task::perform(
                sqlite_singleton_flag::load(defaults.toast_arrangement),
                |toast_arrangement| {
                    NotificationMessage::Preference(ToastPreferenceMessage::ToastArrangementLoaded(
                        toast_arrangement,
                    ))
                },
            ),
        ])
    }
}

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    pub(super) fn update_preference(
        &mut self,
        preference: ToastPreferenceMessage,
        placement: &Placement,
        config: &Config,
    ) -> Task<Routed> {
        match preference {
            ToastPreferenceMessage::ToggleAlertSound => {
                self.settings.alert_sound = self.settings.alert_sound.toggled();
                logged_failure_task(
                    "singleton flag: save".to_owned(),
                    sqlite_singleton_flag::save(self.settings.alert_sound),
                )
            }
            ToastPreferenceMessage::AlertSoundLoaded(alert_sound) => {
                self.settings.alert_sound = alert_sound;
                Task::none()
            }
            ToastPreferenceMessage::ToggleToastArrangement => {
                self.settings.toast_arrangement = self.settings.toast_arrangement.toggled();
                self.reposition(placement, config);
                logged_failure_task(
                    "singleton flag: save".to_owned(),
                    sqlite_singleton_flag::save(self.settings.toast_arrangement),
                )
            }
            ToastPreferenceMessage::ToastArrangementLoaded(toast_arrangement) => {
                self.settings.toast_arrangement = toast_arrangement;
                self.reposition(placement, config);
                Task::none()
            }
        }
    }
}
