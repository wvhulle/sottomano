use crate::notification_toasts::{
    announced_change::ChangeToastRequest, ongoing_toast::OngoingToast,
};

#[derive(Debug, Clone)]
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

impl<Interaction> ToastRequests<Interaction> {
    pub fn map_messages<Lifted>(
        self,
        lift: impl Fn(Interaction) -> Lifted,
    ) -> ToastRequests<Lifted> {
        ToastRequests {
            ongoing_toasts: self
                .ongoing_toasts
                .into_iter()
                .map(|toast| toast.map_messages(&lift))
                .collect(),
            changes: self
                .changes
                .into_iter()
                .map(|change| change.map_message(&lift))
                .collect(),
        }
    }
}
