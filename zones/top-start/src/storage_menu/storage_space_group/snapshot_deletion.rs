use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    IndexedIndicator, IndicatorNode, IndicatorState, NodeStateMessage, Presence, PressStates,
    SectionNode,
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

pub struct SnapshotDeletionState;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapshotDeletionSection {
    Progress,
}

pub fn snapshot_deletion_indicator()
-> IndexedIndicator<SnapshotDeletionState, SnapshotDeletionSection, (), FilesystemCard> {
    IndexedIndicator {
        node: SnapshotDeletionState,
        sections: BTreeMap::from([(
            SnapshotDeletionSection::Progress,
            SectionNode::<SnapshotDeletionState, FilesystemCard>::listed(
                FilesystemUsageSource::NAME,
                |_node, input, _config, _clock| {
                    input.usage.section(|_| snapshot_deletion_section())
                },
            ),
        )]),
        press_states: PressStates::default(),
    }
}

impl Display for SnapshotDeletionState {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Snapshot deletion")
    }
}

impl IndicatorNode<FilesystemCard> for SnapshotDeletionState {
    fn presence(&self, input: FilesystemInput<'_>) -> Presence {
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
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::Trash(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: FilesystemInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NodeStateMessage> {
        ControlledValue::Uncontrolled(panel_text(&config.theme.font, "in progress").into())
    }
}
