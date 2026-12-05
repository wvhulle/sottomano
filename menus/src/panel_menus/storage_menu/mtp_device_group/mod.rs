mod device_storage_indicator;

use iced::{Subscription, Task};
use maud::html;
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
    notification_toasts::membership_changes::{MemberBaseline, membership_changes},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    desktop_notifications::spec_categories::NotificationCategory,
    portable_media_devices::{PortableMediaDevice, PortableMediaDevices},
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::event_sounds::PresenceSounds;

use crate::group_indicators::{
    group_notices::{GroupUpdate, ShellNotice},
    indicator_group_content::{IndicatorGroupContent, IndicatorListing},
    indicator_group_interaction::IndicatorGroupInteraction,
    subscribed_snapshot::SubscribedSnapshot,
};

#[derive(Debug)]
pub enum MtpDeviceMessage {
    Snapshot(SnapshotDelivery<PortableMediaDevices>),
}

fn device_group_identity(device: &PortableMediaDevice) -> IndicatorGroupIdentity {
    IndicatorGroupIdentity::durable(
        IndicatorGroupFamily::PortableDevice,
        device.instance_key.clone(),
    )
}

fn device_notice(
    device: &PortableMediaDevice,
    summary_text: &'static str,
    category: NotificationCategory,
) -> ShellNotice {
    ShellNotice::new(
        IndicatorGroupFamily::PortableDevice,
        Phosphor::DeviceTablet(Weight::Regular).into(),
        summary_text,
        category,
        IndicatorGroupInteraction::expand_group(device_group_identity(device)),
    )
    .with_body(html! { (device.name) })
}

#[derive(Default)]
pub struct MtpDeviceGroup {
    portable_devices: SubscribedSnapshot<PortableMediaDevices>,
}

impl MtpDeviceGroup {
    pub fn subscription(buses: &DesktopBuses) -> Subscription<MtpDeviceMessage> {
        snapshot_subscription::<PortableMediaDevices>(buses.clone()).map(MtpDeviceMessage::Snapshot)
    }

    pub fn update(
        &mut self,
        message: MtpDeviceMessage,
        clock: Clock,
        sounds: &PresenceSounds,
    ) -> GroupUpdate<MtpDeviceMessage> {
        let MtpDeviceMessage::Snapshot(delivery) = message;
        let baseline = match self.portable_devices.get() {
            Some(portable_devices) => MemberBaseline::Delivered(portable_devices.devices.clone()),
            None => MemberBaseline::Awaiting,
        };
        self.portable_devices.receive(delivery, clock);
        let Some(portable_devices) = self.portable_devices.get() else {
            return GroupUpdate::from(Task::none());
        };
        let changes = membership_changes(&baseline, &portable_devices.devices, |device| {
            device.instance_key.clone()
        });
        let appeared = changes.appeared.iter().map(|device| {
            device_notice(
                device,
                "Device connected",
                NotificationCategory::DeviceAdded,
            )
            .with_sound(&sounds.appeared)
        });
        let disappeared = changes.disappeared.iter().map(|device| {
            device_notice(
                device,
                "Device disconnected",
                NotificationCategory::DeviceRemoved,
            )
            .with_sound(&sounds.disappeared)
        });
        GroupUpdate::from(Task::none()).with_notices(appeared.chain(disappeared))
    }

    fn device_group(device: &PortableMediaDevice) -> IndicatorGroupContent<'_> {
        let headline_indicator = device_storage_indicator::storage_access_headline(device)
            .with_headline_glyph(Phosphor::DeviceTablet(Weight::Regular).into());
        IndicatorGroupContent::expandable_instance(
            device_group_identity(device),
            IndicatorGroupTitle::Named(device.name.clone().into()),
            headline_indicator,
            move || IndicatorListing::Listed(device_storage_indicator::storage_access_rows(device)),
        )
    }

    #[must_use]
    pub fn group_contents(&self) -> Vec<IndicatorGroupContent<'_>> {
        self.portable_devices
            .get()
            .map(|portable_devices| portable_devices.devices.as_slice())
            .unwrap_or_default()
            .iter()
            .map(|device| Self::device_group(device))
            .collect()
    }
}
