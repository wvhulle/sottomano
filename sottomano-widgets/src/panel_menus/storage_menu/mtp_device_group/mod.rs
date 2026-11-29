mod device_storage_indicator;

use iced::{Subscription, Task};
use sottomano_desktop_sources::{
    SnapshotDelivery,
    portable_media_devices::{PortableMediaDevice, PortableMediaDevices},
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};

use crate::{
    background_work::snapshot_subscription,
    clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    group_indicators::{
        indicator_group_content::{
            IndicatorGroupContent, IndicatorGroupExpansionMessage, IndicatorListing,
            KeyedExpansions,
        },
        indicator_group_identity::{
            IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle,
        },
    },
    widgets::subscribed_snapshot::SubscribedSnapshot,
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

    pub fn update(&mut self, message: MtpDeviceMessage, clock: Clock) -> Task<MtpDeviceMessage> {
        let MtpDeviceMessage::Snapshot(delivery) = message;
        self.portable_devices.receive(delivery, clock);
        match self.portable_devices.get() {
            Some(portable_devices) => self.expansions.track(
                portable_devices
                    .devices
                    .iter()
                    .map(|device| device.instance_key.clone()),
            ),
            None => self.expansions.clear(),
        }
        Task::none()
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
