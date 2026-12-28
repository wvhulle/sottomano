use maud::html;
use sottomano_panel_nodes::{
    group_indicators::{
        group_notices::ShellNotice,
        node_tree::{KeyedGroupMessage, MenuGroup, settle_discovered_groups},
    },
    group_menus::group_menu_state::GroupMenuMessage,
};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    menu_handles::menu_group_keys::StorageGroupKey,
    notification_toasts::membership_changes::{MemberBaseline, membership_changes},
};
use sottomano_system_readings::portable_media_devices::PortableMediaDevice;
use sottomano_toml_config::{Config, notification_categories::NotificationCategory};

pub use self::portable_device_card::{PortableDeviceCard, PortableDeviceMessage};
use super::{StorageMenu, menu_routing::StorageMenuMessage};

mod device_access;
pub(crate) mod portable_device_card;
mod storage_space;

fn device_group_identity(device: &PortableMediaDevice) -> IndicatorGroupKey {
    IndicatorGroupKey::durable(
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
        GroupMenuMessage::expand_group(device_group_identity(device)),
    )
    .with_body(html! { (device.name) })
}

impl From<KeyedGroupMessage<StorageGroupKey, PortableDeviceMessage>> for StorageMenuMessage {
    fn from(keyed: KeyedGroupMessage<StorageGroupKey, PortableDeviceMessage>) -> Self {
        let StorageGroupKey::PortableDevice(instance_key) = keyed.key else {
            unreachable!("only a portable device card sends portable device messages")
        };
        StorageMenuMessage::PortableDevice(instance_key, keyed.message)
    }
}

impl TryFrom<StorageMenuMessage> for PortableDeviceMessage {
    type Error = StorageMenuMessage;

    fn try_from(message: StorageMenuMessage) -> Result<Self, StorageMenuMessage> {
        match message {
            StorageMenuMessage::PortableDevice(_instance_key, message) => Ok(message),
            other => Err(other),
        }
    }
}

impl StorageMenu {
    pub(super) fn reconcile_portable_cards(&mut self) -> Vec<StorageGroupKey> {
        let Some(portable_devices) = self.portable_devices.get() else {
            return Vec::new();
        };
        let discovered = portable_devices.devices.iter().map(|device| {
            (
                StorageGroupKey::PortableDevice(device.instance_key.clone()),
                move || -> Box<dyn MenuGroup<StorageMenu>> {
                    Box::new(PortableDeviceCard::new(
                        device.clone(),
                        device_group_identity(device),
                    ))
                },
            )
        });
        settle_discovered_groups(
            &mut self.groups,
            |key| matches!(key, StorageGroupKey::PortableDevice(_)),
            discovered,
        )
    }

    pub(super) fn portable_membership_notices(
        &self,
        baseline: &MemberBaseline<PortableMediaDevice>,
        config: &Config,
    ) -> Vec<ShellNotice> {
        let Some(portable_devices) = self.portable_devices.get() else {
            return Vec::new();
        };
        let sounds = &config.panel_menus.storage.portable_device.sounds;
        let changes = membership_changes(baseline, &portable_devices.devices, |device| {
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
        appeared.chain(disappeared).collect()
    }
}
