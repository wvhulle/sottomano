use iced::{Task, window::Id};
use sottomano_system_readings::desktop_notifications::notification_data::close_reason;
use sottomano_toml_config::Config;

use super::super::{HoveredToast, NotificationLayer};
use crate::{
    background_runtime::clock::Clock,
    hover_cards::{HoverCardMessage, PointerPresence, PopupMessage},
    notification_toasts::{
        ToastKind, ToastLayerHost, ongoing_toast::ToastMuting,
        toast_messages::ToastLifecycleMessage,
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
            ToastLifecycleMessage::MuteSource(id) => {
                let mute_message =
                    self.showing()
                        .find(|toast| toast.data.id == id)
                        .and_then(|toast| match &toast.kind {
                            ToastKind::Ongoing {
                                muting: ToastMuting::Mutes(mute_message),
                                ..
                            } => Some(mute_message.clone()),
                            ToastKind::Ongoing { .. } | ToastKind::Event { .. } => None,
                        });
                Task::batch(
                    mute_message
                        .map(Task::done)
                        .into_iter()
                        .chain([self.close_all(
                            [id],
                            close_reason::DISMISSED,
                            config,
                            clock.instant,
                        )]),
                )
            }
            ToastLifecycleMessage::Dismiss(id) => {
                self.snooze_ongoing_toast(id);
                self.close_all([id], close_reason::DISMISSED, config, clock.instant)
            }
            ToastLifecycleMessage::CloseRequested(id) => Task::batch([
                self.drop_held(id),
                self.close_all([id], close_reason::CLOSED_BY_CALL, config, clock.instant),
            ]),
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
}
