use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::portable_media_devices::{
    DeviceStorage, DeviceStorageAccess, MtpReadPath, PortableMediaDevice, PortableMediaDevices,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{MtpDeviceGroup, MtpDeviceMessage};
use crate::group_indicators::{
    gauge::percent_fill,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge},
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_node::{Held, Indicator, PanelNode},
};

const STORAGE_INDICATOR_NAME: &str = "Device storage";
const LOCKED_INDICATOR_NAME: &str = "Device lock";
const HELD_INDICATOR_NAME: &str = "Device access";

fn storage_section(storage: &DeviceStorage) -> Section {
    Section::new(
        storage.description.clone(),
        dictionary_table([
            LabeledValue::new("Used", Quantity::share(percent_fill(storage.used_pct()))),
            LabeledValue::new("Free", Quantity::size(storage.free)),
            LabeledValue::new("Capacity", Quantity::size(storage.capacity)),
        ]),
    )
}

fn device_section(device: &PortableMediaDevice) -> Section {
    Section::new(
        "Device",
        dictionary_table([
            LabeledValue::new("Serial", device.instance_key.as_str()),
            LabeledValue::new(
                "Read through",
                match device.read_path {
                    MtpReadPath::KdeKioDaemon => "KDE KIO daemon",
                    MtpReadPath::DirectUsb => "direct USB session",
                },
            ),
        ]),
    )
}

pub enum DeviceAccessKind<'model> {
    Locked,
    Held,
    WholeDevice,
    Storage(&'model DeviceStorage),
}

pub struct DeviceAccess<'model> {
    pub mtp: &'model MtpDeviceGroup,
    pub device: &'model PortableMediaDevice,
    pub kind: DeviceAccessKind<'model>,
}

impl DeviceAccess<'_> {
    fn used_pct(&self) -> i64 {
        match (&self.kind, &self.device.storage_access) {
            (DeviceAccessKind::Storage(storage), _) => storage.used_pct(),
            (DeviceAccessKind::WholeDevice, DeviceStorageAccess::Unlocked(storages)) => {
                let capacity: u64 = storages
                    .iter()
                    .map(|storage| storage.capacity.as_u64())
                    .sum();
                let used: u64 = storages.iter().map(|storage| storage.used().as_u64()).sum();
                (used * 100)
                    .checked_div(capacity)
                    .map_or(0, u64::cast_signed)
            }
            _ => 0,
        }
    }
}

impl<'model> PanelNode<'model> for DeviceAccess<'model> {
    type Message = MtpDeviceMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(match self.kind {
            DeviceAccessKind::Locked => LOCKED_INDICATOR_NAME,
            DeviceAccessKind::Held => HELD_INDICATOR_NAME,
            DeviceAccessKind::WholeDevice | DeviceAccessKind::Storage(_) => STORAGE_INDICATOR_NAME,
        })
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            match self.kind {
                DeviceAccessKind::Locked => Phosphor::Lock(Weight::Regular),
                DeviceAccessKind::Held => Phosphor::LockKey(Weight::Regular),
                DeviceAccessKind::WholeDevice | DeviceAccessKind::Storage(_) => {
                    Phosphor::HardDrive(Weight::Regular)
                }
            }
            .into(),
        )
    }

    fn status(&self) -> StatusLook {
        match self.kind {
            DeviceAccessKind::Locked => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
            DeviceAccessKind::Held => StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
            DeviceAccessKind::WholeDevice | DeviceAccessKind::Storage(_) => StatusLook::default(),
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let device = self.device;
        match (&self.kind, &device.storage_access) {
            (DeviceAccessKind::Locked, _) => vec![
                Section::new(
                    "Locked",
                    dictionary_table([LabeledValue::new(
                        "Storage",
                        "listed once the device is unlocked",
                    )]),
                ),
                device_section(device),
            ],
            (DeviceAccessKind::Held, _) => vec![
                Section::new(
                    "In use",
                    dictionary_table([LabeledValue::new(
                        "Storage",
                        "another program holds the MTP session",
                    )]),
                ),
                device_section(device),
            ],
            (DeviceAccessKind::Storage(storage), _) => {
                vec![storage_section(storage), device_section(device)]
            }
            (DeviceAccessKind::WholeDevice, DeviceStorageAccess::Unlocked(storages)) => storages
                .iter()
                .map(storage_section)
                .chain([device_section(device)])
                .collect(),
            (DeviceAccessKind::WholeDevice, _) => vec![device_section(device)],
        }
    }
}

impl<'model> Indicator<'model> for DeviceAccess<'model> {
    type Reading = PortableMediaDevices;

    fn reading(&self) -> Held<'model, PortableMediaDevices> {
        Held::from(&self.mtp.portable_devices)
    }

    fn readout(
        &self,
        _devices: &'model PortableMediaDevices,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        match self.kind {
            DeviceAccessKind::Locked | DeviceAccessKind::Held => IndicatorReadout::default(),
            DeviceAccessKind::WholeDevice | DeviceAccessKind::Storage(_) => {
                let fill = percent_fill(self.used_pct());
                IndicatorReadout {
                    gauge: ReadoutGauge::Gauged { fill, live: fill },
                    ..IndicatorReadout::default()
                }
            }
        }
    }
}

pub(super) fn device_accesses<'model>(
    mtp: &'model MtpDeviceGroup,
    device: &'model PortableMediaDevice,
) -> Vec<DeviceAccess<'model>> {
    match &device.storage_access {
        DeviceStorageAccess::Locked => vec![DeviceAccess {
            mtp,
            device,
            kind: DeviceAccessKind::Locked,
        }],
        DeviceStorageAccess::HeldByAnotherProgram => vec![DeviceAccess {
            mtp,
            device,
            kind: DeviceAccessKind::Held,
        }],
        DeviceStorageAccess::Unlocked(storages) => storages
            .iter()
            .map(|storage| DeviceAccess {
                mtp,
                device,
                kind: DeviceAccessKind::Storage(storage),
            })
            .collect(),
    }
}

pub(super) fn device_headline<'model>(
    mtp: &'model MtpDeviceGroup,
    device: &'model PortableMediaDevice,
) -> DeviceAccess<'model> {
    DeviceAccess {
        mtp,
        device,
        kind: match &device.storage_access {
            DeviceStorageAccess::Locked => DeviceAccessKind::Locked,
            DeviceStorageAccess::HeldByAnotherProgram => DeviceAccessKind::Held,
            DeviceStorageAccess::Unlocked(_) => DeviceAccessKind::WholeDevice,
        },
    }
}
