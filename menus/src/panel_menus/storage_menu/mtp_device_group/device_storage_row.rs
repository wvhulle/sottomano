use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::Activity,
};
use sottomano_system_readings::portable_media_devices::{
    DeviceStorage, DeviceStorageAccess, MtpReadPath, PortableMediaDevice,
};
use sottomano_toml_config::severity::Severity;

use super::PortableDeviceNode;
use crate::group_indicators::{
    gauge::percent_fill,
    group_indicator::{GroupIndicator, IndicatorRefresh},
    indicator_drawing::ReadoutGauge,
    indicator_group_content::GroupEvent,
    panel_node::{Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
};

const STORAGE_INDICATOR_NAME: &str = "Device storage";
const LOCKED_INDICATOR_NAME: &str = "Device lock";
const HELD_INDICATOR_NAME: &str = "Device access";

pub(super) fn storage_access_headline(device: &PortableMediaDevice) -> GroupIndicator<'_> {
    match &device.storage_access {
        DeviceStorageAccess::Locked => locked_indicator(device),
        DeviceStorageAccess::HeldByAnotherProgram => held_indicator(device),
        DeviceStorageAccess::Unlocked(storages) => {
            let capacity: u64 = storages
                .iter()
                .map(|storage| storage.capacity.as_u64())
                .sum();
            let used: u64 = storages.iter().map(|storage| storage.used().as_u64()).sum();
            let used_pct = (used * 100)
                .checked_div(capacity)
                .map_or(0, u64::cast_signed);
            gauged_storage_indicator(used_pct).with_hover_card(Box::new(move |_| {
                storages
                    .iter()
                    .map(storage_section)
                    .chain([device_section(device)])
                    .collect()
            }))
        }
    }
}

pub(super) fn storage_access_rows(device: &PortableMediaDevice) -> Vec<GroupIndicator<'_>> {
    match &device.storage_access {
        DeviceStorageAccess::Locked => vec![locked_indicator(device)],
        DeviceStorageAccess::HeldByAnotherProgram => vec![held_indicator(device)],
        DeviceStorageAccess::Unlocked(storages) => storages
            .iter()
            .map(|storage| {
                gauged_storage_indicator(storage.used_pct()).with_hover_card(Box::new(move |_| {
                    vec![storage_section(storage), device_section(device)]
                }))
            })
            .collect(),
    }
}

fn gauged_storage_indicator<'view>(used_pct: i64) -> GroupIndicator<'view> {
    let fill = percent_fill(used_pct);
    GroupIndicator::glyph_only(
        STORAGE_INDICATOR_NAME,
        Phosphor::HardDrive(Weight::Regular).into(),
    )
    .with_gauge(ReadoutGauge::Gauged { fill, live: fill })
}

fn locked_indicator(device: &PortableMediaDevice) -> GroupIndicator<'_> {
    GroupIndicator::glyph_only(
        LOCKED_INDICATOR_NAME,
        Phosphor::Lock(Weight::Regular).into(),
    )
    .with_activity(Activity::Off)
    .with_hover_card(Box::new(move |_| {
        vec![
            Section::new(
                "Locked",
                dictionary_table([LabeledValue::new(
                    "Storage",
                    "listed once the device is unlocked",
                )]),
            ),
            device_section(device),
        ]
    }))
}

fn held_indicator(device: &PortableMediaDevice) -> GroupIndicator<'_> {
    GroupIndicator::glyph_only(
        HELD_INDICATOR_NAME,
        Phosphor::LockKey(Weight::Regular).into(),
    )
    .with_severity(Severity::Warning)
    .with_hover_card(Box::new(move |_| {
        vec![
            Section::new(
                "In use",
                dictionary_table([LabeledValue::new(
                    "Storage",
                    "another program holds the MTP session",
                )]),
            ),
            device_section(device),
        ]
    }))
}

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

pub struct DeviceStorageRow<'model> {
    pub group: PortableDeviceNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for DeviceStorageRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
