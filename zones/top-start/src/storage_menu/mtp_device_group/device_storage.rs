use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::{Gauge, percent_fill},
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::portable_media_devices::{
    DeviceStorage, DeviceStorageAccess, MtpReadPath, PortableMediaDevice,
    PortableMediaDevicesSource,
};
use sottomano_toml_config::{Config, severity::Severity};

const LOCKED_INDICATOR_NAME: &str = "Device lock";
const HELD_INDICATOR_NAME: &str = "Device access";

fn storage_section(
    devices: &LatestSourceValue<PortableMediaDevicesSource>,
    storage: &DeviceStorage,
) -> Section {
    devices.titled_section("Storage", |_| {
        SectionBody::from(dictionary_table([
            LabeledValue::new("Description", storage.description.as_str()),
            LabeledValue::new("Used", Quantity::share(percent_fill(storage.used_pct()))),
            LabeledValue::new("Free", Quantity::size(storage.free)),
            LabeledValue::new("Capacity", Quantity::size(storage.capacity)),
        ]))
    })
}

fn device_section(
    devices: &LatestSourceValue<PortableMediaDevicesSource>,
    device: &PortableMediaDevice,
) -> Section {
    devices.titled_section("Device", |_| {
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessKind {
    Locked,
    Held,
    Storage(String),
}

impl AccessKind {
    pub fn row_name(&self) -> NodeName {
        match self {
            AccessKind::Locked => NodeName::fixed(LOCKED_INDICATOR_NAME),
            AccessKind::Held => NodeName::fixed(HELD_INDICATOR_NAME),
            AccessKind::Storage(description) => NodeName::Named(description.clone().into()),
        }
    }
}

pub fn access_kinds(device: &PortableMediaDevice) -> Vec<AccessKind> {
    match &device.storage_access {
        DeviceStorageAccess::Locked => vec![AccessKind::Locked],
        DeviceStorageAccess::HeldByAnotherProgram => vec![AccessKind::Held],
        DeviceStorageAccess::Unlocked(storages) => storages
            .iter()
            .map(|storage| AccessKind::Storage(storage.description.clone()))
            .collect(),
    }
}

pub fn whole_device_used_percent(device: &PortableMediaDevice) -> i64 {
    let DeviceStorageAccess::Unlocked(storages) = &device.storage_access else {
        return 0;
    };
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

pub struct DeviceAccessRow {
    pub kind: AccessKind,
    pub state: IndicatorState,
}

impl DeviceAccessRow {
    fn storage<'node>(&self, device: &'node PortableMediaDevice) -> Option<&'node DeviceStorage> {
        let (AccessKind::Storage(description), DeviceStorageAccess::Unlocked(storages)) =
            (&self.kind, &device.storage_access)
        else {
            return None;
        };
        storages
            .iter()
            .find(|storage| storage.description == *description)
    }

    pub fn sections(
        &self,
        devices: &LatestSourceValue<PortableMediaDevicesSource>,
        device: &PortableMediaDevice,
    ) -> Vec<Section> {
        match &self.kind {
            AccessKind::Locked => vec![
                devices.titled_section("Locked", |_| {
                    SectionBody::from(dictionary_table([LabeledValue::new(
                        "Storage",
                        "listed once the device is unlocked",
                    )]))
                }),
                device_section(devices, device),
            ],
            AccessKind::Held => vec![
                devices.titled_section("In use", |_| {
                    SectionBody::from(dictionary_table([LabeledValue::new(
                        "Storage",
                        "another program holds the MTP session",
                    )]))
                }),
                device_section(devices, device),
            ],
            AccessKind::Storage(_) => self
                .storage(device)
                .map(|storage| storage_section(devices, storage))
                .into_iter()
                .chain([device_section(devices, device)])
                .collect(),
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        let look = match self.kind {
            AccessKind::Locked => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
            AccessKind::Held => StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
            AccessKind::Storage(_) => StatusLook::default(),
        };

        IconGlyph::from(match self.kind {
            AccessKind::Locked => Phosphor::Lock(Weight::Regular),
            AccessKind::Held => Phosphor::LockKey(Weight::Regular),
            AccessKind::Storage(_) => Phosphor::HardDrive(Weight::Regular),
        })
        .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        device: &'node PortableMediaDevice,
    ) -> Element<'node, NodeStateMessage> {
        match self.storage(device) {
            Some(storage) => used_gauge(config, storage.used_pct()),
            None => Space::new().into(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct DeviceAccessFromParent<'parent> {
    pub device: &'parent PortableMediaDevice,
    pub devices: &'parent LatestSourceValue<PortableMediaDevicesSource>,
}

impl PanelNode for DeviceAccessRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = DeviceAccessFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.kind.row_name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config, from_parent.device))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, from_parent.device))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent.device),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for DeviceAccessRow {
    fn name(&self) -> NodeName {
        self.kind.row_name()
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(self.sections(from_parent.devices, from_parent.device))
    }
}
