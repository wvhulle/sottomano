use iced::{Task, time::Instant, window::Id};
use sottomano_app_integration::terminal::focus_terminal_pane;
use sottomano_compositor_model::{
    compositor_ids::WindowId,
    compositor_requests::{CompositorRequest, FocusFollow},
};
use sottomano_system_readings::{
    blocking_background_work::blocking,
    desktop_notifications::notification_data::{CloseReason, Outbound, Residency},
    desktop_windows_apps::{
        terminal_pairing::{ShellHosting, WindowProcesses},
        window_edge_placement::Placement,
    },
};
use sottomano_toml_config::Config;

use super::super::{DEFAULT_ACTION, NotificationLayer, toast_lifecycle::ExitPace};
use crate::{
    background_runtime::layer_surfaces::{ActivationTokenOutcome, activation_token_request},
    hover_cards::PopupMessage,
    notification_toasts::{
        ToastLayerHost,
        toast_identity::{ToastId, closed_signals},
        toast_messages::{NotificationMessage, ToastActivationMessage},
    },
};

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    fn previewed_file(&self, id: &ToastId) -> Option<String> {
        self.showing()
            .find(|toast| toast.id == *id)?
            .icons
            .previewed_file()
            .and_then(|file| {
                let file_text = file.to_str().map(str::to_owned);
                if file_text.is_none() {
                    tracing::warn!(
                        toast = ?id,
                        file = %file.display(),
                        "previewed file is not unicode, so it cannot be opened or copied"
                    );
                }
                file_text
            })
    }

    pub(super) fn open_previewed_file(
        &mut self,
        id: ToastId,
        config: &Config,
        now: Instant,
    ) -> Task<Routed> {
        let Some(file) = self.previewed_file(&id) else {
            return Task::none();
        };
        Task::batch([
            Task::done(Routed::from(PopupMessage::OpenUrl(file))),
            self.close_all([id], CloseReason::Dismissed, config, now),
        ])
    }

    pub(super) fn copy_previewed_file_path(&self, id: &ToastId) -> Task<Routed> {
        self.previewed_file(id).map_or_else(Task::none, |file| {
            Task::done(Routed::from(PopupMessage::CopyText(file)))
        })
    }

    pub(super) fn activate_action(
        &mut self,
        id: ToastId,
        key: &str,
        desktop_windows: DesktopWindows<'_>,
        config: &Config,
        now: Instant,
        toast_surface_on: &dyn Fn(&str) -> Option<Id>,
    ) -> Task<Routed> {
        if let Some(routed_message) = self.routed_message_for(&id, key) {
            self.snooze_ongoing_toast(&id);
            return Task::batch([
                Task::done(routed_message),
                self.close_all([id], CloseReason::Dismissed, config, now),
            ]);
        }
        let declares_default_action = self.showing().any(|notif| {
            notif.id == id
                && notif
                    .data
                    .actions
                    .iter()
                    .any(|action| action.key == DEFAULT_ACTION)
        });
        if key == DEFAULT_ACTION && declares_default_action {
            return self.hand_default_action_back_to_sender(&id, toast_surface_on);
        }

        let survives_action_invocation = self
            .showing()
            .any(|toast| toast.id == id && toast.data.residency == Residency::Resident);
        let placement = desktop_windows.placement;
        let window_action = self.anchored_window_id(&id, placement).and_then(|window| {
            let window_task = action_on_window(key, window, placement)?;
            Some(match key {
                DEFAULT_ACTION | "move" => {
                    window_task.chain(self.focus_sender_pane(&id, window, desktop_windows))
                }
                _ => window_task,
            })
        });
        let activation = match window_action {
            Some(task) => task,
            None if key == DEFAULT_ACTION => Task::none(),
            None => match &id {
                ToastId::Bus(notification) => self.emit_in_order(vec![Outbound::ActionInvoked {
                    id: *notification,
                    key: key.to_owned(),
                }]),
                ToastId::Ongoing(_)
                | ToastId::ChangeAnnouncement(_)
                | ToastId::CompositorFailure(_)
                | ToastId::ChangeWatchFailure(_)
                | ToastId::MissingTerminal(_)
                | ToastId::ShellNotice(_)
                | ToastId::FinishedCommand { .. } => Task::none(),
            },
        };

        if survives_action_invocation {
            activation
        } else {
            activation.chain(self.close_all([id], CloseReason::Dismissed, config, now))
        }
    }

    fn focus_sender_pane(
        &self,
        id: &ToastId,
        window: WindowId,
        desktop_windows: DesktopWindows<'_>,
    ) -> Task<Routed> {
        let Some(toast) = self.showing().find(|toast| toast.id == *id) else {
            return Task::none();
        };
        let Some(shell_pid) = toast
            .data
            .sender_ancestry
            .iter()
            .copied()
            .find(|&ancestor_pid| {
                desktop_windows.window_processes.shell_hosting(ancestor_pid)
                    == ShellHosting::HostedIn(window)
            })
        else {
            return Task::none();
        };
        let Some(program) = desktop_windows.placement.window_program(window) else {
            return Task::none();
        };
        Task::future(blocking("terminal pane focus", move || {
            if let Err(focus_failure) = focus_terminal_pane(&program.app_id, program.pid, shell_pid)
            {
                tracing::debug!(
                    shell = %shell_pid,
                    error = %focus_failure,
                    "toast could not focus its terminal pane"
                );
            }
        }))
        .discard()
    }

    fn hand_default_action_back_to_sender(
        &self,
        id: &ToastId,
        toast_surface_on: &dyn Fn(&str) -> Option<Id>,
    ) -> Task<Routed> {
        let toast_surface = self
            .showing()
            .find(|toast| toast.id == *id)
            .and_then(|toast| toast.place.assigned_output())
            .and_then(toast_surface_on);
        let Some(toast_surface) = toast_surface else {
            return Task::done(Routed::from(NotificationMessage::Activation(
                ToastActivationMessage::DefaultActivated {
                    id: id.clone(),
                    token: ActivationTokenOutcome::Unavailable,
                },
            )));
        };

        let token_request = activation_token_request(toast_surface);
        let id = id.clone();
        Task::batch([
            Task::done(Routed::from(token_request.surface_request)),
            Task::future(token_request.token_arrival).map(move |token| {
                Routed::from(NotificationMessage::Activation(
                    ToastActivationMessage::DefaultActivated {
                        id: id.clone(),
                        token,
                    },
                ))
            }),
        ])
    }

    pub(super) fn invoke_default(
        &mut self,
        id: ToastId,
        token: ActivationTokenOutcome,
        config: &Config,
        now: Instant,
    ) -> Task<Routed> {
        let ToastId::Bus(notification) = id else {
            return Task::none();
        };
        let survives_action_invocation = self
            .showing()
            .any(|toast| toast.id == id && toast.data.residency == Residency::Resident);
        let action_invoked = Outbound::ActionInvoked {
            id: notification,
            key: DEFAULT_ACTION.to_owned(),
        };
        let mut outbound = match token {
            ActivationTokenOutcome::Issued(token) => vec![
                Outbound::ActivationToken {
                    id: notification,
                    token,
                },
                action_invoked,
            ],
            ActivationTokenOutcome::Unavailable => vec![action_invoked],
        };

        if survives_action_invocation {
            return self.emit_in_order(outbound);
        }

        outbound.extend(closed_signals(
            self.withdraw_showing([id], ExitPace::Dismissed, config, now),
            CloseReason::Dismissed,
        ));
        self.emit_in_order(outbound)
    }
}

#[derive(Clone, Copy)]
pub(super) struct DesktopWindows<'windows> {
    pub(super) placement: &'windows Placement,
    pub(super) window_processes: &'windows WindowProcesses,
}

fn action_on_window<Routed: ToastLayerHost>(
    key: &str,
    window: WindowId,
    placement: &Placement,
) -> Option<Task<Routed>> {
    match key {
        DEFAULT_ACTION => Some(Task::done(Routed::from(CompositorRequest::FocusWindow(
            window,
        )))),
        "quit" => Some(Task::done(Routed::from(CompositorRequest::CloseWindow(
            window,
        )))),
        "move" => Some(
            placement
                .active_workspace_for_move()
                .map_or_else(Task::none, |target| {
                    Task::done(Routed::from(CompositorRequest::MoveWindowToWorkspace {
                        window,
                        workspace: target,
                        focus_follow: FocusFollow::FollowWindow,
                    }))
                }),
        ),
        _ => None,
    }
}
