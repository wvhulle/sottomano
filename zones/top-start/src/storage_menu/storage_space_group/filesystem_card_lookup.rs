use sottomano_panel_nodes::group_indicators::node_tree::CardedNode;
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::NodeName,
};
use sottomano_toml_config::Config;

use super::mounted_filesystem_group::FilesystemCard;

impl FilesystemCard {
    pub fn name(&self) -> NodeName {
        NodeName::Named(format!("Filesystem {}", self.mount.primary_mount_point().display()).into())
    }

    pub fn card(&self, config: &Config, clock: Clock, row_name: &NodeName) -> Option<HoverCard> {
        let headline_name = self.filesystem_space.name();
        let row_name = self.state.headline_row(row_name, &headline_name);
        match row_name {
            name if *name == self.filesystem_space.name() => Some(
                self.filesystem_space
                    .hover_card(config, clock, &self.usage, &self.state),
            ),
            name if *name == self.subvolume_failure.name() => {
                Some(self.subvolume_failure.hover_card(
                    config,
                    clock,
                    &self.subvolume_usage,
                    &self.state,
                ))
            }
            name if *name == self.snapshot_deletion.name() => Some(
                self.snapshot_deletion
                    .hover_card(config, clock, &self.usage, &self.state),
            ),
            name => self
                .properties
                .iter()
                .find(|mounted_property| mounted_property.name() == *name)
                .map(|mounted_property| {
                    mounted_property.hover_card(config, clock, &self.usage, &self.state)
                })
                .or_else(|| {
                    self.subvolumes
                        .values()
                        .find(|subvolume| subvolume.name() == *name)
                        .map(|subvolume| {
                            subvolume.hover_card(config, clock, self.subvolume_input(), &self.state)
                        })
                }),
        }
    }
}
