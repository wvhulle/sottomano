use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::{Gauge, percent_fill},
    node_tree::{ChildState, IndicatorNode, NodeStateMessage, SectionNode, panel_node::PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::portable_media_devices::{
    DeviceStorage, DeviceStorageAccess, MtpReadPath, PortableMediaDevice,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::portable_device_card::{PortableDeviceCard, PortableDeviceInput};

fn storage_section(storage: &DeviceStorage) -> SectionBody {
    SectionBody::from(dictionary_table([
        LabeledValue::new("Description", storage.description.as_str()),
        LabeledValue::new("Used", Quantity::share(percent_fill(storage.used_pct()))),
        LabeledValue::new("Free", Quantity::size(storage.free)),
        LabeledValue::new("Capacity", Quantity::size(storage.capacity)),
    ]))
}

fn device_section(input: PortableDeviceInput<'_>) -> Section {
    let device = input.device;
    input.devices.section(|_| {
        SectionBody::from(dictionary_table([
            LabeledValue::new("Serial", device.instance_key.as_str()),
            LabeledValue::new(
                "Read through",
                match device.read_path {
                    MtpReadPath::KdeKioDaemon => "KDE KIO daemon",
                    MtpReadPath::DirectUsb => "direct USB session",
                },
            ),
        ]))
    })
}

fn access_section(input: PortableDeviceInput<'_>, storage_note: &'static str) -> Section {
    input.devices.section(|_| {
        SectionBody::from(dictionary_table([LabeledValue::new(
            "Storage",
            storage_note,
        )]))
    })
}

pub fn whole_device_used_percent(storages: &[DeviceStorage]) -> i64 {
    let capacity: u64 = storages
        .iter()
        .map(|storage| storage.capacity.as_u64())
        .sum();
    let used: u64 = storages.iter().map(|storage| storage.used().as_u64()).sum();
    (used * 100)
        .checked_div(capacity)
        .map_or(0, u64::cast_signed)
}

pub fn used_gauge<'node, Message: 'node>(
    config: &Config,
    used_percent: i64,
) -> Element<'node, Message> {
    Gauge::new(
        percent_fill(used_percent),
        StatusLook::default(),
        config.theme.font.icon_size_px,
        config.theme.line_widths.fill_gauges,
    )
    .into()
}

pub struct DeviceLock {
    pub state: ChildState,
    pub sections: BTreeMap<DeviceLockSection, SectionNode<DeviceLock>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeviceLockSection {
    Access,
    Device,
}

impl Default for DeviceLock {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    DeviceLockSection::Access,
                    SectionNode::<DeviceLock>::listed("Locked", |_node, input, _config, _clock| {
                        access_section(input, "listed once the device is unlocked")
                    }),
                ),
                (
                    DeviceLockSection::Device,
                    SectionNode::<DeviceLock>::listed("Device", |_node, input, _config, _clock| {
                        device_section(input)
                    }),
                ),
            ]),
        }
    }
}

impl Display for DeviceLock {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Device lock")
    }
}

impl Index<DeviceLockSection> for DeviceLock {
    type Output = SectionNode<DeviceLock>;

    fn index(&self, section: DeviceLockSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DeviceLock {
    type ChildKey = DeviceLockSection;
    type Child = SectionNode<DeviceLock>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PortableDeviceInput<'parent>;
    type Message = NodeStateMessage;

    fn child_keys(&self) -> impl Iterator<Item = DeviceLockSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PortableDeviceCard> for DeviceLock {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: PortableDeviceInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        let look = StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        };
        IconGlyph::from(Phosphor::Lock(Weight::Regular))
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        _input: PortableDeviceInput<'node>,
        _config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NodeStateMessage> {
        ControlledValue::Uncontrolled(Space::new().into())
    }
}
pub struct DeviceAccess {
    pub state: ChildState,
    pub sections: BTreeMap<DeviceAccessSection, SectionNode<DeviceAccess>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeviceAccessSection {
    Access,
    Device,
}

impl Default for DeviceAccess {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    DeviceAccessSection::Access,
                    SectionNode::<DeviceAccess>::listed(
                        "In use",
                        |_node, input, _config, _clock| {
                            access_section(input, "another program holds the MTP session")
                        },
                    ),
                ),
                (
                    DeviceAccessSection::Device,
                    SectionNode::<DeviceAccess>::listed(
                        "Device",
                        |_node, input, _config, _clock| device_section(input),
                    ),
                ),
            ]),
        }
    }
}

impl Display for DeviceAccess {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Device access")
    }
}

impl Index<DeviceAccessSection> for DeviceAccess {
    type Output = SectionNode<DeviceAccess>;

    fn index(&self, section: DeviceAccessSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DeviceAccess {
    type ChildKey = DeviceAccessSection;
    type Child = SectionNode<DeviceAccess>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PortableDeviceInput<'parent>;
    type Message = NodeStateMessage;

    fn child_keys(&self) -> impl Iterator<Item = DeviceAccessSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PortableDeviceCard> for DeviceAccess {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: PortableDeviceInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        let look = StatusLook {
            severity: Severity::Warning,
            ..StatusLook::default()
        };
        IconGlyph::from(Phosphor::LockKey(Weight::Regular))
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        _input: PortableDeviceInput<'node>,
        _config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NodeStateMessage> {
        ControlledValue::Uncontrolled(Space::new().into())
    }
}

pub struct StorageSpace {
    pub state: ChildState,
    pub description: String,
    pub sections: BTreeMap<StorageSpaceSection, SectionNode<StorageSpace>>,
}

impl StorageSpace {
    fn storage<'device>(
        &self,
        device: &'device PortableMediaDevice,
    ) -> Option<&'device DeviceStorage> {
        let DeviceStorageAccess::Unlocked(storages) = &device.storage_access else {
            return None;
        };
        storages
            .iter()
            .find(|storage| storage.description == self.description)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StorageSpaceSection {
    Storage,
    Device,
}

impl StorageSpace {
    #[must_use]
    pub fn new(description: String) -> Self {
        Self {
            state: ChildState::default(),
            description,
            sections: BTreeMap::from([
                (
                    StorageSpaceSection::Storage,
                    SectionNode::<StorageSpace>::listed(
                        "Storage",
                        |node, input, _config, _clock| {
                            input.devices.section(|_| match node.storage(input.device) {
                                Some(storage) => storage_section(storage),
                                None => SectionBody {
                                    caption: Caption::Uncaptioned,
                                    content: SectionContent::Paragraph(
                                        "the storage is no longer listed".into(),
                                    ),
                                },
                            })
                        },
                    ),
                ),
                (
                    StorageSpaceSection::Device,
                    SectionNode::<StorageSpace>::listed(
                        "Device",
                        |_node, input, _config, _clock| device_section(input),
                    ),
                ),
            ]),
        }
    }
}

impl Display for StorageSpace {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.description)
    }
}

impl Index<StorageSpaceSection> for StorageSpace {
    type Output = SectionNode<StorageSpace>;

    fn index(&self, section: StorageSpaceSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for StorageSpace {
    type ChildKey = StorageSpaceSection;
    type Child = SectionNode<StorageSpace>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PortableDeviceInput<'parent>;
    type Message = NodeStateMessage;

    fn child_keys(&self) -> impl Iterator<Item = StorageSpaceSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PortableDeviceCard> for StorageSpace {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: PortableDeviceInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::HardDrive(Weight::Regular)).view(
            config.theme.font.icon_size_px,
            StatusLook::default().glyph_color(),
        )
    }

    fn value<'node>(
        &'node self,
        input: PortableDeviceInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NodeStateMessage> {
        ControlledValue::Uncontrolled(match self.storage(input.device) {
            Some(storage) => used_gauge(config, storage.used_pct()),
            None => Space::new().into(),
        })
    }
}
