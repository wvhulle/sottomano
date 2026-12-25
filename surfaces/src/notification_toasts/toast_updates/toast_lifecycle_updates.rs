use iced::{Task, window::Id};
use sottomano_system_readings::desktop_notifications::notification_data::CloseReason;
use sottomano_toml_config::Config;

use super::super::{HoveredToast, NotificationLayer, toast_lifecycle::ToastPresence};
use crate::{
    background_runtime::clock::Clock,
    hover_cards::{
        HoverCardMessage, PointerPresence, PopupMessage,
        hover_card_body::shown_hover_card::AlertWatch,
    },
    notification_toasts::{
        ToastLayerHost, toast_identity::ToastId, toast_messages::ToastLifecycleMessage,
    },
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
                self.snooze_ongoing_toast(&id);
                self.close_all([id], CloseReason::Dismissed, config)
            }
            ToastLifecycleMessage::CloseRequested(id) => self.close_by_call(vec![id], config),
            ToastLifecycleMessage::CloseTagged { program, tag } => {
                let tagged = self.tagged_toast_ids(&program, &tag);
                self.close_by_call(tagged, config)
            }
            ToastLifecycleMessage::SenderLeft(peer_name) => {
                let bound = self.toast_ids_bound_to_sender(&peer_name);
                self.close_by_call(bound, config)
            }
            ToastLifecycleMessage::ExpiryDue => self.expire(config, clock.instant),
            ToastLifecycleMessage::Reply { id, message } => {
                self.update_reply(id, message, toast_surface_on, config, clock.instant)
            }
            ToastLifecycleMessage::OpenFile(id) => self.open_previewed_file(id, config),
            ToastLifecycleMessage::CopyFilePath(id) => self.copy_previewed_file_path(&id),
            ToastLifecycleMessage::CardAppeared(id) => self.ring_settled_chime(&id),
            ToastLifecycleMessage::CardCollapsed(id) => {
                self.live
                    .retain(|toast| toast.id != id || toast.presence == ToastPresence::Shown);
                Task::none()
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

    fn close_by_call(&mut self, toast_ids: Vec<ToastId>, config: &Config) -> Task<Routed> {
        let held_drops: Vec<Task<Routed>> = toast_ids
            .iter()
            .map(|toast_id| self.drop_held(toast_id))
            .collect();
        let shown_closes = self.close_all(toast_ids, CloseReason::ClosedByCall, config);
        Task::batch(held_drops.into_iter().chain([shown_closes]))
    }
}
