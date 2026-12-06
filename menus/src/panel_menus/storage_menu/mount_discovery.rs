use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::{
    SnapshotSource, disk_storage::block_filesystem_mounts::BlockFilesystemDiscovery,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub(super) fn block_filesystem_discovery_hover_card(
    discovery: &BlockFilesystemDiscovery,
) -> Vec<Section> {
    vec![Section::new(
        "Mount points",
        dictionary_table(discovery.filesystems.iter().map(|filesystem| {
            LabeledValue::new(
                filesystem.primary_mount_point().display().to_string(),
                filesystem.fs_type.clone(),
            )
        })),
    )]
}

pub struct MountDiscovery<'model> {
    pub discovery: &'model SubscribedSnapshot<BlockFilesystemDiscovery>,
    pub refresh: IndicatorGroupInteraction,
}

impl<'model> PanelNode<'model> for MountDiscovery<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(BlockFilesystemDiscovery::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Folders(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.discovery
            .sections_described_by(block_filesystem_discovery_hover_card)
    }
}

impl<'model> Indicator<'model> for MountDiscovery<'model> {
    type Reading = BlockFilesystemDiscovery;

    fn reading(&self) -> Held<'model, BlockFilesystemDiscovery> {
        Held::from(self.discovery)
    }

    fn listed(&self, _discovery: &'model BlockFilesystemDiscovery) -> Presence {
        Presence::Unlisted
    }

    fn refresh(&self, _config: &Config) -> Refresh<PanelMenusMessage, IndicatorGroupInteraction> {
        Refresh::Interaction(self.refresh.clone())
    }
}
