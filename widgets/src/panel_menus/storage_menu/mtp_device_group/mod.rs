mod device_storage_indicator;

use iced::{Subscription, Task};
use maud::html;
use sottomano_system_readings::{
    SnapshotDelivery,
    desktop_notifications::spec_categories::NotificationCategory,
    portable_media_devices::{PortableMediaDevice, PortableMediaDevices},
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::event_sounds::PresenceSounds;

use crate::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    group_indicators::{
        indicator_group_content::{
            IndicatorGroupContent, IndicatorGroupExpansionMessage, IndicatorListing,
            KeyedExpansions,
        },
        indicator_group_identity::{
            IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle,
        },
        indicator_group_interaction::IndicatorGroupInteraction,
        subscribed_snapshot::SubscribedSnapshot,
    },
    notification_toasts::{
        membership_changes::{MemberBaseline, membership_changes},
        shell_notice::{GroupUpdate, ShellNotice},
    },
    panel_menus::storage_menu::menu_routing::StorageMenuInteraction,
};

#[derive(Debug)]
pub enum MtpDeviceMessage {
    Snapshot(SnapshotDelivery<PortableMediaDevices>),
}

#[derive(Debug, Clone)]
pub enum MtpDeviceInteraction {
    Expansion {
        instance_key: String,
        expansion: IndicatorGroupExpansionMessage,
    },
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
        IndicatorGroupInteraction::from(StorageMenuInteraction::MtpDevice(
            MtpDeviceInteraction::Expansion {
                instance_key: device.instance_key.clone(),
                expansion: IndicatorGroupExpansionMessage::Expand,
            },
        )),
    )
    .with_body(html! { (device.name) })
}

#[derive(Default)]
pub struct MtpDeviceGroup {
    portable_devices: SubscribedSnapshot<PortableMediaDevices>,
    expansions: KeyedExpansions<String>,
}

impl MtpDeviceGroup {
    pub fn collapse(&mut self) {
        self.expansions.collapse();
    }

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
            self.expansions.clear();
            return GroupUpdate::from(Task::none());
        };
        self.expansions.track(
            portable_devices
                .devices
                .iter()
                .map(|device| device.instance_key.clone()),
        );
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

    pub fn interact(&mut self, interaction: MtpDeviceInteraction) -> Task<MtpDeviceMessage> {
        let MtpDeviceInteraction::Expansion {
            instance_key,
            expansion,
        } = interaction;
        self.expansions.update(&instance_key, expansion);
        Task::none()
    }

    fn device_group<'view>(
        &'view self,
        device: &'view PortableMediaDevice,
    ) -> Option<IndicatorGroupContent<'view>> {
        let expansion = self.expansions.expansions.get(&device.instance_key)?;
        let headline_indicator = device_storage_indicator::storage_access_headline(device)
            .with_headline_glyph(Phosphor::DeviceTablet(Weight::Regular).into());
        let instance_key = device.instance_key.clone();
        Some(IndicatorGroupContent::expandable_instance(
            IndicatorGroupIdentity::durable(
                IndicatorGroupFamily::PortableDevice,
                device.instance_key.clone(),
            ),
            IndicatorGroupTitle::Named(device.name.clone().into()),
            headline_indicator,
            expansion,
            move |expansion| MtpDeviceInteraction::Expansion {
                instance_key: instance_key.clone(),
                expansion,
            },
            IndicatorListing::Listed(device_storage_indicator::storage_access_rows(device)),
        ))
    }

    #[must_use]
    pub fn group_contents(&self) -> Vec<IndicatorGroupContent<'_>> {
        self.portable_devices
            .get()
            .map(|portable_devices| portable_devices.devices.as_slice())
            .unwrap_or_default()
            .iter()
            .filter_map(|device| self.device_group(device))
            .collect()
    }
}
