use sottomano_system_readings::desktop_notifications::{
    notification_data::{NotificationData, NotifyingAppName, SenderBusBinding},
    vendor_hints::StackTag,
};

use super::{NotificationLayer, ToastAdmission, ToastLayerHost};

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    pub(super) fn stacked_predecessors(&self, data: &NotificationData) -> Vec<u32> {
        match &data.stack_tag {
            StackTag::Tagged(_) => self
                .showing()
                .filter(|shown| shown.data.id != data.id)
                .filter(|shown| shown.data.app_name == data.app_name)
                .filter(|shown| shown.data.stack_tag == data.stack_tag)
                .map(|shown| shown.data.id)
                .collect(),
            StackTag::Untagged => Vec::new(),
        }
    }

    fn live_and_held(&self) -> impl Iterator<Item = &NotificationData> {
        let held: &[NotificationData] = match &self.admission {
            ToastAdmission::HoldingForQuietHours { held } => held,
            ToastAdmission::Showing => &[],
        };
        self.live
            .iter()
            .map(|notification| &notification.data)
            .chain(held)
    }

    pub(super) fn tagged_toast_ids(&self, program: &str, tag: &str) -> Vec<u32> {
        let program_name = NotifyingAppName::Named(program.to_owned());
        let stack_tag = StackTag::Tagged(tag.to_owned());
        self.live_and_held()
            .filter(|data| data.app_name == program_name && data.stack_tag == stack_tag)
            .map(|data| data.id)
            .collect()
    }

    pub(super) fn toast_ids_bound_to_sender(&self, peer_name: &str) -> Vec<u32> {
        self.live_and_held()
            .filter(|data| {
                matches!(&data.sender_binding, SenderBusBinding::ClosesWithSender(bound) if bound == peer_name)
            })
            .map(|data| data.id)
            .collect()
    }
}
