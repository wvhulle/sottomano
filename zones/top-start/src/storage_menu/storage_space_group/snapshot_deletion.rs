use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeStateMessage, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::{
    Source,
    disk_storage::{
        bcachefs_filesystem_space::SnapshotDeletion,
        mounted_filesystem_usage::{Filesystem, FilesystemUsageSource},
    },
};
use sottomano_toml_config::Config;

use super::mounted_filesystem_group::{FilesystemCard, FilesystemInput};

fn snapshot_deletion_section() -> SectionBody {
    SectionBody::from(dictionary_table([
        LabeledValue::new("Snapshot deletion", "in progress"),
        LabeledValue::new("Free space", "grows as it finishes"),
    ]))
}

pub struct SnapshotDeletionState {
    pub state: ChildState,
    pub sections: BTreeMap<SnapshotDeletionSection, SectionNode<SnapshotDeletionState>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapshotDeletionSection {
    Progress,
}

impl Default for SnapshotDeletionState {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                SnapshotDeletionSection::Progress,
                SectionNode::<SnapshotDeletionState>::listed(
                    FilesystemUsageSource::NAME,
                    |_node, input, _config, _clock| {
                        input.usage.section(|_| snapshot_deletion_section())
                    },
                ),
            )]),
        }
    }
}

impl Display for SnapshotDeletionState {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Snapshot deletion")
    }
}

impl Index<SnapshotDeletionSection> for SnapshotDeletionState {
    type Output = SectionNode<SnapshotDeletionState>;

    fn index(&self, section: SnapshotDeletionSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SnapshotDeletionState {
    type ChildKey = SnapshotDeletionSection;
    type Child = SectionNode<SnapshotDeletionState>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = FilesystemInput<'parent>;
    type Message = NodeStateMessage;

    fn child_keys(&self) -> impl Iterator<Item = SnapshotDeletionSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<FilesystemCard> for SnapshotDeletionState {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: FilesystemInput<'_>, _clock: Clock) -> Presence {
        match input.usage.get().map(|usage| &usage.filesystem) {
            Some(Filesystem::Bcachefs(space))
                if space.snapshot_deletion == SnapshotDeletion::Running =>
            {
                Presence::Listed
            }
            Some(_) | None => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: FilesystemInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::Trash(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: FilesystemInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NodeStateMessage> {
        ControlledValue::Uncontrolled(panel_text(&config.theme.font, "in progress").into())
    }
}
