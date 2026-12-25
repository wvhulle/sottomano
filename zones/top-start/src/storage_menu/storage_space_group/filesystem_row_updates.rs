use std::{iter, mem, path::PathBuf};

use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, IndicatorState, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use super::{
    filesystem_properties::FilesystemProperty,
    filesystem_usage::filesystem_usage_alert,
    mounted_filesystem_group::{FilesystemCard, FilesystemMessage},
    subvolume_usage::{SubvolumeSpace, subvolume_row_name},
};

impl FilesystemCard {
    pub(super) fn usage_alerts(
        &mut self,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<FilesystemMessage> {
        let Some(usage) = self.usage.get() else {
            return NodeAction::None;
        };
        let space_alert = self
            .filesystem_space
            .state
            .raised(
                &filesystem_usage_alert(usage, config.panel_menus.storage.filesystem.free_space),
                &self.filesystem_space.name(),
                config,
                clock,
                &self.state,
            )
            .map(FilesystemMessage::FilesystemSpace);
        let property_alerts = self.properties.iter_mut().filter_map(|mounted_property| {
            let alert = mounted_property.property_alert(usage, config)?;
            let property = mounted_property.property;
            Some(
                mounted_property
                    .state
                    .raised(&alert, &mounted_property.name(), config, clock, &self.state)
                    .map(move |message| FilesystemMessage::Property(property, message)),
            )
        });
        NodeAction::Batch(iter::once(space_alert).chain(property_alerts).collect())
    }

    pub(super) fn reconcile_subvolumes(&mut self) {
        let Some(subvolume_usage) = self.subvolume_usage.get() else {
            return;
        };
        let mut previous_subvolumes = mem::take(&mut self.subvolumes);
        let group_state = &self.state;
        let stored = &self.stored;
        self.subvolumes = subvolume_usage
            .subvolumes
            .iter()
            .map(|subvolume_reading| {
                let path = subvolume_reading.path.clone();
                let subvolume = previous_subvolumes.remove(&path).unwrap_or_else(|| {
                    let mut fresh_state =
                        IndicatorState::from(group_state.row_key(&subvolume_row_name(&path)));
                    stored.prepare(&mut fresh_state);
                    SubvolumeSpace {
                        path: path.clone(),
                        state: fresh_state,
                    }
                });
                (path, subvolume)
            })
            .collect();
    }

    pub(super) fn properties_update(
        &mut self,
        properties: &[FilesystemProperty],
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<FilesystemMessage> {
        NodeAction::Batch(
            self.properties
                .iter_mut()
                .filter(|mounted_property| properties.contains(&mounted_property.property))
                .map(|mounted_property| {
                    let property = mounted_property.property;
                    mounted_property
                        .update(message.clone(), config, clock, &self.state)
                        .map(move |message| FilesystemMessage::Property(property, message))
                })
                .collect(),
        )
    }

    pub(super) fn subvolumes_update(
        &mut self,
        paths: &[PathBuf],
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<FilesystemMessage> {
        NodeAction::Batch(
            paths
                .iter()
                .filter_map(|path| {
                    let subvolume = self.subvolumes.get_mut(path)?;
                    let subvolume_path = path.clone();
                    Some(
                        subvolume
                            .update(message.clone(), config, clock, &self.state)
                            .map(move |message| {
                                FilesystemMessage::Subvolume(subvolume_path.clone(), message)
                            }),
                    )
                })
                .collect(),
        )
    }

    pub(super) fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<FilesystemMessage> {
        let properties: Vec<FilesystemProperty> = self
            .properties
            .iter()
            .map(|mounted_property| mounted_property.property)
            .collect();
        let paths: Vec<PathBuf> = self.subvolumes.keys().cloned().collect();
        NodeAction::Batch(vec![
            self.filesystem_space
                .update(message.clone(), config, clock, &self.state)
                .map(FilesystemMessage::FilesystemSpace),
            self.subvolume_failure
                .update(message.clone(), config, clock, &self.state)
                .map(FilesystemMessage::SubvolumeFailure),
            self.snapshot_deletion
                .update(message.clone(), config, clock, &self.state)
                .map(FilesystemMessage::SnapshotDeletion),
            self.properties_update(&properties, message, config, clock),
            self.subvolumes_update(&paths, message, config, clock),
        ])
    }
}
