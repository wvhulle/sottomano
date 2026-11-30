use iced::Task;
use sottomano_compositor_model::compositor_requests::CompositorRequest;

use crate::{
    group_indicators::app_window_focus::AppWindowFocus,
    notification_toasts::shell_notice::{GroupUpdate, ShellNotice},
};

pub enum ShellRequest<Message> {
    FocusAppWindow(AppWindowFocus<Message>),
    Compositor(CompositorRequest),
    RequestIcons,
    ReflowToasts,
    ReservePanelSpace,
    DismissMenu,
    ReleaseHeldToasts,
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
            ShellRequest::ReflowToasts => ShellRequest::ReflowToasts,
            ShellRequest::ReservePanelSpace => ShellRequest::ReservePanelSpace,
            ShellRequest::DismissMenu => ShellRequest::DismissMenu,
            ShellRequest::ReleaseHeldToasts => ShellRequest::ReleaseHeldToasts,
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
