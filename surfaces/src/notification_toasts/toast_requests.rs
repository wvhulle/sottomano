use crate::notification_toasts::{
    announced_change::ChangeToastRequest, ongoing_toast::OngoingToast,
};

pub struct ToastRequests<Interaction> {
    pub ongoing_toasts: Vec<OngoingToast<Interaction>>,
    pub changes: Vec<ChangeToastRequest<Interaction>>,
}

impl<Interaction> Default for ToastRequests<Interaction> {
    fn default() -> Self {
        Self {
            ongoing_toasts: Vec::new(),
            changes: Vec::new(),
        }
    }
}

impl<Interaction> FromIterator<ToastRequests<Interaction>> for ToastRequests<Interaction> {
    fn from_iter<Groups: IntoIterator<Item = ToastRequests<Interaction>>>(groups: Groups) -> Self {
        groups
            .into_iter()
            .fold(Self::default(), |mut requests, group| {
                requests.ongoing_toasts.extend(group.ongoing_toasts);
                requests.changes.extend(group.changes);
                requests
            })
    }
}
