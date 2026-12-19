use std::mem;

use iced::{Task, time::Instant, window::Id};
use iced_exwlshell::reexport::KeyboardInteractivity;
use sottomano_system_readings::desktop_notifications::notification_data::{CloseReason, Outbound};
use sottomano_toml_config::Config;

use super::{NotificationLayer, toast_lifecycle::ExitPace};
use crate::{
    background_runtime::layer_surfaces::SurfaceRequest,
    notification_toasts::{
        ToastLayerHost,
        toast_identity::{ToastId, closed_signals},
        toast_messages::ReplyMessage,
    },
};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ReplyFocus {
    Typing {
        id: ToastId,
        toast_surface: Id,
    },
    #[default]
    Idle,
}

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    pub(super) fn update_reply(
        &mut self,
        id: ToastId,
        message: ReplyMessage,
        toast_surface_on: &dyn Fn(&str) -> Option<Id>,
        config: &Config,
        now: Instant,
    ) -> Task<Routed> {
        match message {
            ReplyMessage::PointerEntered => self.claim_keyboard(&id, toast_surface_on),
            ReplyMessage::PointerLeft if self.reply_draft_text(&id).is_empty() => {
                self.release_keyboard()
            }
            ReplyMessage::PointerLeft => Task::none(),
            ReplyMessage::Edited(text) => {
                if let Some(notif) = self.live.iter_mut().find(|toast| toast.id == id) {
                    notif.reply_draft = text;
                }
                self.sync_countdowns(now);
                Task::none()
            }
            ReplyMessage::Submitted => self.submit_reply(id, config, now),
        }
    }

    pub(super) fn release_orphaned_keyboard(&mut self) -> Task<Routed> {
        match &self.reply_focus {
            ReplyFocus::Typing { id, .. } if !self.showing().any(|toast| toast.id == *id) => {
                self.release_keyboard()
            }
            ReplyFocus::Typing { .. } | ReplyFocus::Idle => Task::none(),
        }
    }

    fn reply_draft_text(&self, id: &ToastId) -> &str {
        self.live
            .iter()
            .find(|toast| toast.id == *id)
            .map_or("", |toast| toast.reply_draft.as_str())
    }

    fn claim_keyboard(
        &mut self,
        id: &ToastId,
        toast_surface_on: &dyn Fn(&str) -> Option<Id>,
    ) -> Task<Routed> {
        if matches!(&self.reply_focus, ReplyFocus::Typing { id: typing, .. } if typing == id) {
            return Task::none();
        }
        let toast_surface = self
            .showing()
            .find(|toast| toast.id == *id)
            .and_then(|toast| toast.place.assigned_output())
            .and_then(toast_surface_on);
        let Some(toast_surface) = toast_surface else {
            return Task::none();
        };
        let released = self.release_keyboard();
        self.reply_focus = ReplyFocus::Typing {
            id: id.clone(),
            toast_surface,
        };
        Task::batch([
            released,
            keyboard_interactivity(toast_surface, KeyboardInteractivity::OnDemand),
        ])
    }

    fn release_keyboard(&mut self) -> Task<Routed> {
        match mem::take(&mut self.reply_focus) {
            ReplyFocus::Typing { toast_surface, .. } => {
                keyboard_interactivity(toast_surface, KeyboardInteractivity::None)
            }
            ReplyFocus::Idle => Task::none(),
        }
    }

    fn submit_reply(&mut self, id: ToastId, config: &Config, now: Instant) -> Task<Routed> {
        let text = self
            .live
            .iter_mut()
            .find(|toast| toast.id == id)
            .map(|toast| mem::take(&mut toast.reply_draft))
            .unwrap_or_default();
        if text.trim().is_empty() {
            return Task::none();
        }
        let ToastId::Bus(notification) = id else {
            return Task::none();
        };
        let withdrawn = self.withdraw_showing([id], ExitPace::Dismissed, config, now);
        let outbound = [Outbound::Replied {
            id: notification,
            text,
        }]
        .into_iter()
        .chain(closed_signals(withdrawn, CloseReason::Dismissed))
        .collect();
        Task::batch([self.emit_in_order(outbound), self.release_keyboard()])
    }
}

fn keyboard_interactivity<Routed: ToastLayerHost>(
    toast_surface: Id,
    interactivity: KeyboardInteractivity,
) -> Task<Routed> {
    Task::done(Routed::from(SurfaceRequest::KeyboardInteractivity {
        surface: toast_surface,
        interactivity,
    }))
}
