use iced::Task;
use sottomano_compositor_model::compositor_requests::CompositorRequest;
use sottomano_surfaces::{
    notification_toasts::toast_messages::NotificationMessage,
    window_list::window_preferences::WindowPreferenceMessage,
    workspace_switcher::switcher_state::WorkspaceSwitcherMessage,
};
use sottomano_system_commands::desktop_windows_apps::status_notifier_tray_activation::TrayCommand;

use crate::group_indicators::{
    app_window_focus::AppWindowFocus,
    group_notices::{GroupUpdate, ShellNotice},
};

pub enum ShellRequest<Message> {
    FocusAppWindow(AppWindowFocus<Message>),
    Compositor(CompositorRequest),
    RequestIcons,
    ReservePanelSpace,
    DismissMenu,
    Notification(NotificationMessage),
    WorkspaceSwitcher(WorkspaceSwitcherMessage),
    WindowPreference(WindowPreferenceMessage),
    SendTrayCommand(TrayCommand),
}

impl<Message> ShellRequest<Message> {
    fn map<Lifted>(self, lift: impl Fn(Message) -> Lifted) -> ShellRequest<Lifted> {
        match self {
            ShellRequest::FocusAppWindow(focus) => ShellRequest::FocusAppWindow(AppWindowFocus {
                owner: focus.owner,
                unmatched: lift(focus.unmatched),
            }),
            ShellRequest::Compositor(request) => ShellRequest::Compositor(request),
            ShellRequest::RequestIcons => ShellRequest::RequestIcons,
            ShellRequest::ReservePanelSpace => ShellRequest::ReservePanelSpace,
            ShellRequest::DismissMenu => ShellRequest::DismissMenu,
            ShellRequest::Notification(notification) => ShellRequest::Notification(notification),
            ShellRequest::WorkspaceSwitcher(switcher_message) => {
                ShellRequest::WorkspaceSwitcher(switcher_message)
            }
            ShellRequest::WindowPreference(preference) => {
                ShellRequest::WindowPreference(preference)
            }
            ShellRequest::SendTrayCommand(command) => ShellRequest::SendTrayCommand(command),
        }
    }
}

pub struct MenuUpdate<Message> {
    pub task: Task<Message>,
    pub notices: Vec<ShellNotice>,
    pub requests: Vec<ShellRequest<Message>>,
}

impl<Message> From<Task<Message>> for MenuUpdate<Message> {
    fn from(task: Task<Message>) -> Self {
        Self {
            task,
            notices: Vec::new(),
            requests: Vec::new(),
        }
    }
}

impl<Message> From<GroupUpdate<Message>> for MenuUpdate<Message> {
    fn from(group_update: GroupUpdate<Message>) -> Self {
        Self {
            task: group_update.task,
            notices: group_update.notices,
            requests: Vec::new(),
        }
    }
}

impl<Message> From<ShellRequest<Message>> for MenuUpdate<Message> {
    fn from(request: ShellRequest<Message>) -> Self {
        Self {
            task: Task::none(),
            notices: Vec::new(),
            requests: vec![request],
        }
    }
}

impl<Message> MenuUpdate<Message> {
    #[must_use]
    pub fn with_request(mut self, request: ShellRequest<Message>) -> Self {
        self.requests.push(request);
        self
    }
}

impl<Message: Send + 'static> MenuUpdate<Message> {
    #[must_use]
    pub fn map<Lifted: Send + 'static>(
        self,
        lift: impl Fn(Message) -> Lifted + Clone + Send + 'static,
    ) -> MenuUpdate<Lifted> {
        MenuUpdate {
            task: self.task.map(lift.clone()),
            notices: self.notices,
            requests: self
                .requests
                .into_iter()
                .map(|request| request.map(&lift))
                .collect(),
        }
    }
}

impl<Message: Send + 'static> FromIterator<MenuUpdate<Message>> for MenuUpdate<Message> {
    fn from_iter<Updates: IntoIterator<Item = MenuUpdate<Message>>>(updates: Updates) -> Self {
        updates
            .into_iter()
            .fold(MenuUpdate::from(Task::none()), |merged, update| {
                MenuUpdate {
                    task: Task::batch([merged.task, update.task]),
                    notices: merged.notices.into_iter().chain(update.notices).collect(),
                    requests: merged.requests.into_iter().chain(update.requests).collect(),
                }
            })
    }
}
