use iced::{Task, time::Instant, window::Id};
use sottomano_system_readings::desktop_notifications::notification_data::close_reason;
use sottomano_toml_config::Config;

use super::super::{HoveredToast, NotificationLayer};
use crate::{
    background_runtime::clock::Clock,
    hover_cards::{
        HoverCardMessage, PointerPresence, PopupMessage,
        hover_card_body::hover_card_source_delivery::AlertWatch,
    },
    notification_toasts::{ToastLayerHost, toast_messages::ToastLifecycleMessage},
};

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    pub(super) fn update_lifecycle(
        &mut self,
        message: ToastLifecycleMessage,
        config: &Config,
        clock: Clock,
        toast_surface_on: &dyn Fn(&str) -> Option<Id>,
    ) -> Task<Routed> {
        match message {
            ToastLifecycleMessage::HoverChanged {
                id,
                pointer_presence,
            } => {
                match pointer_presence {
                    PointerPresence::PointedAt => self.hovered = HoveredToast::Hovered(id),
                    PointerPresence::NotPointedAt if self.hovered == HoveredToast::Hovered(id) => {
                        self.hovered = HoveredToast::Unhovered;
                    }
                    PointerPresence::NotPointedAt => {}
                }
                self.sync_countdowns(clock.instant);
                Task::none()
            }
            ToastLifecycleMessage::MuteIndicator(indicator) => {
                Task::done(Routed::from(PopupMessage::ToggleAlertWatch {
                    indicator,
                    current: AlertWatch::Watched,
                }))
            }
            ToastLifecycleMessage::TogglePanelPin(indicator) => {
                Task::done(Routed::from(PopupMessage::TogglePanelPin(indicator)))
            }
            ToastLifecycleMessage::Dismiss(id) => {
                self.snooze_ongoing_toast(id);
                self.close_all([id], close_reason::DISMISSED, config, clock.instant)
            }
            ToastLifecycleMessage::CloseRequested(id) => {
                self.close_by_call(vec![id], config, clock.instant)
            }
            ToastLifecycleMessage::CloseTagged { program, tag } => {
                let tagged = self.tagged_toast_ids(&program, &tag);
                self.close_by_call(tagged, config, clock.instant)
            }
            ToastLifecycleMessage::SenderLeft(peer_name) => {
                let bound = self.toast_ids_bound_to_sender(&peer_name);
                self.close_by_call(bound, config, clock.instant)
            }
            ToastLifecycleMessage::ExpiryDue => self.expire(config, clock.instant),
            ToastLifecycleMessage::Reply { id, message } => {
                self.update_reply(id, message, toast_surface_on, config, clock.instant)
            }
            ToastLifecycleMessage::OpenFile(id) => {
                self.open_previewed_file(id, config, clock.instant)
            }
            ToastLifecycleMessage::CopyFilePath(id) => self.copy_previewed_file_path(id),
            ToastLifecycleMessage::CardsSettled { toast_ids } => {
                self.ring_settled_chimes(&toast_ids, &config.notification_toasts.sound_theme)
            }
            ToastLifecycleMessage::CardsLaidOut {
                output,
                toast_cards,
            } => Task::done(Routed::from(PopupMessage::HoverCard(
                HoverCardMessage::ToastCardsLaidOut {
                    output,
                    toast_cards,
                },
            ))),
        }
    }

    fn close_by_call(
        &mut self,
        toast_ids: Vec<u32>,
        config: &Config,
        now: Instant,
    ) -> Task<Routed> {
        let held_drops: Vec<Task<Routed>> = toast_ids
            .iter()
            .map(|&toast_id| self.drop_held(toast_id))
            .collect();
        let shown_closes = self.close_all(toast_ids, close_reason::CLOSED_BY_CALL, config, now);
        Task::batch(held_drops.into_iter().chain([shown_closes]))
    }
}
