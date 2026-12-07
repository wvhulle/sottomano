use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::disk_storage::{
    bcachefs_filesystem_space::SnapshotDeletion, mounted_filesystem_usage::Filesystem,
};
use sottomano_toml_config::Config;

use super::mounted_filesystem_group::FilesystemReadings;
use crate::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode, Presence,
};

pub const SNAPSHOT_DELETION_NAME: &str = "Snapshot deletion";

struct SnapshotDeletionIndicator;

impl SnapshotDeletionIndicator {
    fn hover_card() -> Vec<Section> {
        vec![Section::new(
            "Status",
            dictionary_table([
                LabeledValue::new("Snapshot deletion", "in progress"),
                LabeledValue::new("Free space", "grows as it finishes"),
            ]),
        )]
    }
}

pub struct SnapshotDeletionState {
    pub state: IndicatorState,
}

impl SnapshotDeletionState {
    fn value_view<'node>(
        &self,
        config: &'node Config,
        readings: &'node FilesystemReadings,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(&readings.usage)
            .unlisted_while_missing()
            .view(config, |_usage| match Self::presence(readings) {
                Presence::Listed => panel_text(&config.theme.font, "in progress").into(),
                Presence::Unlisted => Space::new().into(),
            })
    }

    pub fn presence(readings: &FilesystemReadings) -> Presence {
        match readings.usage.get().map(|usage| &usage.filesystem) {
            Some(Filesystem::Bcachefs(space))
                if space.snapshot_deletion == SnapshotDeletion::Running =>
            {
                Presence::Listed
            }
            Some(_) | None => Presence::Unlisted,
        }
    }
}

impl PanelNode for SnapshotDeletionState {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent FilesystemReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Trash(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(self.value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent),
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

impl CardedNode for SnapshotDeletionState {
    fn name(&self) -> NodeName {
        NodeName::fixed(SNAPSHOT_DELETION_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent;
        let sections = {
            readings
                .usage
                .hover_card_with(SnapshotDeletionIndicator::hover_card())
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
