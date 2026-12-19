use sottomano_system_readings::desktop_notifications::{
    notification_data::{NotificationData, NotifyingAppName, SenderBusBinding},
    vendor_hints::StackTag,
};

use super::{HeldNotification, NotificationLayer, ToastAdmission, ToastLayerHost};
use crate::notification_toasts::toast_identity::ToastId;

struct ListedToast<'layer> {
    id: ToastId,
    data: &'layer NotificationData,
}

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    pub(super) fn stacked_predecessors(
        &self,
        id: &ToastId,
        data: &NotificationData,
    ) -> Vec<ToastId> {
        match &data.stack_tag {
            StackTag::Tagged(_) => self
                .showing()
                .filter(|shown| shown.id != *id)
                .filter(|shown| shown.data.app_name == data.app_name)
                .filter(|shown| shown.data.stack_tag == data.stack_tag)
                .map(|shown| shown.id.clone())
                .collect(),
            StackTag::Untagged => Vec::new(),
        }
    }

    fn live_and_held(&self) -> impl Iterator<Item = ListedToast<'_>> {
        let held: &[HeldNotification] = match &self.admission {
            ToastAdmission::HoldingForQuietHours { held } => held,
            ToastAdmission::Showing => &[],
        };
        self.live
            .iter()
            .map(|notification| ListedToast {
                id: notification.id.clone(),
                data: &notification.data,
            })
            .chain(held.iter().map(|held_notification| ListedToast {
                id: ToastId::Bus(held_notification.id),
                data: &held_notification.data,
            }))
    }

    pub(super) fn tagged_toast_ids(&self, program: &str, tag: &str) -> Vec<ToastId> {
        let program_name = NotifyingAppName::Named(program.to_owned());
        let stack_tag = StackTag::Tagged(tag.to_owned());
        self.live_and_held()
            .filter(|listed| {
                listed.data.app_name == program_name && listed.data.stack_tag == stack_tag
            })
            .map(|listed| listed.id)
            .collect()
    }

    pub(super) fn toast_ids_bound_to_sender(&self, peer_name: &str) -> Vec<ToastId> {
        self.live_and_held()
            .filter(|listed| {
                matches!(&listed.data.sender_binding, SenderBusBinding::ClosesWithSender(bound) if bound == peer_name)
            })
            .map(|listed| listed.id)
            .collect()
    }
}
