use iced::Task;
use sottomano_surfaces::notification_toasts::toast_notice::{ActionableToastNotice, ToastNotice};

use crate::group_menus::group_menu_state::GroupMenuMessage;

pub type ShellNotice = ToastNotice<GroupMenuMessage>;
pub type ActionableShellNotice<Message> = ActionableToastNotice<GroupMenuMessage, Message>;

pub struct GroupUpdate<Message> {
    pub task: Task<Message>,
    pub notices: Vec<ShellNotice>,
}

impl<Message> From<Task<Message>> for GroupUpdate<Message> {
    fn from(task: Task<Message>) -> Self {
        Self {
            task,
            notices: Vec::new(),
        }
    }
}

impl<Message> GroupUpdate<Message> {
    #[must_use]
    pub fn with_notices(self, notices: impl IntoIterator<Item = ShellNotice>) -> Self {
        Self {
            notices: self.notices.into_iter().chain(notices).collect(),
            ..self
        }
    }
}
