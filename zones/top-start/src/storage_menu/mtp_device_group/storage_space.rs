use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeStateMessage, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{Caption, SectionBody, SectionContent},
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::portable_media_devices::{
    DeviceStorage, DeviceStorageAccess, PortableMediaDevice,
};
use sottomano_toml_config::Config;

use super::{
    device_access::{device_section, storage_section, used_gauge},
    portable_device_card::{PortableDeviceCard, PortableDeviceInput},
};

pub struct StorageSpace {
    pub state: ChildState,
    pub description: String,
    pub sections: BTreeMap<StorageSpaceSection, SectionNode<StorageSpace>>,
}

impl StorageSpace {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::HardDrive(Weight::Regular).into()
    }

    pub(crate) fn listed_sections() -> BTreeMap<StorageSpaceSection, SectionNode<StorageSpace>> {
        BTreeMap::from([
            (
                StorageSpaceSection::Storage,
                SectionNode::<StorageSpace>::listed("Storage", |node, input, _config, _clock| {
                    input.devices.section(|_| match node.storage(input.device) {
                        Some(storage) => storage_section(storage),
                        None => SectionBody {
                            caption: Caption::Uncaptioned,
                            content: SectionContent::Paragraph(
                                "the storage is no longer listed".into(),
                            ),
                        },
                    })
                }),
            ),
            (
                StorageSpaceSection::Device,
                SectionNode::<StorageSpace>::listed("Device", |_node, input, _config, _clock| {
                    device_section(input)
                }),
            ),
        ])
    }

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
            sections: Self::listed_sections(),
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

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        _input: PortableDeviceInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        self.node_glyph().view(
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
