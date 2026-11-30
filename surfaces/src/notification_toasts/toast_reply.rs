use std::mem;

use iced::{Task, window::Id};
use iced_exwlshell::reexport::KeyboardInteractivity;
use sottomano_system_readings::desktop_notifications::notification_data::{Outbound, close_reason};

use super::{NotificationLayer, ToastContext, toast_lifecycle::ExitPace};
use crate::{
    background_runtime::layer_surfaces::SurfaceRequest,
    notification_toasts::{
        ToastLayerHost, toast_lifecycle::ToastSender, toast_messages::ReplyMessage,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReplyFocus {
    Typing {
        id: u32,
        toast_surface: Id,
    },
    #[default]
    Idle,
}

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    pub(super) fn update_reply(
        &mut self,
        id: u32,
        message: ReplyMessage,
        toast_surface_on: &dyn Fn(&str) -> Option<Id>,
        context: &ToastContext,
    ) -> Task<Routed> {
        match message {
            ReplyMessage::PointerEntered => self.claim_keyboard(id, toast_surface_on),
            ReplyMessage::PointerLeft if self.reply_draft_text(id).is_empty() => {
                self.release_keyboard()
            }
            ReplyMessage::PointerLeft => Task::none(),
            ReplyMessage::Edited(text) => {
                if let Some(notif) = self.live.iter_mut().find(|toast| toast.data.id == id) {
                    notif.reply_draft = text;
                }
                self.sync_countdowns(context.clock.instant);
                Task::none()
            }
            ReplyMessage::Submitted => self.submit_reply(id, context),
        }
    }

    pub(super) fn release_orphaned_keyboard(&mut self) -> Task<Routed> {
        match self.reply_focus {
            ReplyFocus::Typing { id, .. } if !self.showing().any(|toast| toast.data.id == id) => {
                self.release_keyboard()
            }
            ReplyFocus::Typing { .. } | ReplyFocus::Idle => Task::none(),
        }
    }

    fn reply_draft_text(&self, id: u32) -> &str {
        self.live
            .iter()
            .find(|toast| toast.data.id == id)
            .map_or("", |toast| toast.reply_draft.as_str())
    }

    fn claim_keyboard(
        &mut self,
        id: u32,
        toast_surface_on: &dyn Fn(&str) -> Option<Id>,
    ) -> Task<Routed> {
        if matches!(self.reply_focus, ReplyFocus::Typing { id: typing, .. } if typing == id) {
            return Task::none();
        }
        let toast_surface = self
            .showing()
            .find(|toast| toast.data.id == id)
            .and_then(|toast| toast.place.assigned_output())
            .and_then(toast_surface_on);
        let Some(toast_surface) = toast_surface else {
            return Task::none();
        };
        let released = self.release_keyboard();
        self.reply_focus = ReplyFocus::Typing { id, toast_surface };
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

    fn submit_reply(&mut self, id: u32, context: &ToastContext) -> Task<Routed> {
        let text = self
            .live
            .iter_mut()
            .find(|toast| toast.data.id == id)
            .map(|toast| mem::take(&mut toast.reply_draft))
            .unwrap_or_default();
        if text.trim().is_empty() {
            return Task::none();
        }
        let withdrawn = self.withdraw_showing(
            [id],
            ExitPace::Dismissed,
            context.config,
            context.clock.instant,
        );
        let closed = withdrawn
            .into_iter()
            .filter(|id| self.toast_sender_by_id(*id) == Some(ToastSender::DbusClient))
            .map(|id| Outbound::Closed {
                id,
                reason: close_reason::DISMISSED,
            });
        let outbound = [Outbound::Replied { id, text }]
            .into_iter()
            .chain(closed)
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
