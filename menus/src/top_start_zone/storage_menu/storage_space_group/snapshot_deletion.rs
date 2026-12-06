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
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::disk_storage::{
    bcachefs_filesystem_space::SnapshotDeletion, mounted_filesystem_usage::Filesystem,
};
use sottomano_toml_config::Config;

use super::mounted_filesystem_group::{FilesystemReadings, FilesystemRowInput};
use crate::group_indicators::node_tree::{
    IndicatorState, NodeAction, NodePlace, NodeStateMessage, NodeValue, PanelItem, PanelNode,
    Presence,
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
    pub fn name(&self) -> NodeName {
        NodeName::fixed(SNAPSHOT_DELETION_NAME)
    }

    pub fn presence(&self, readings: &FilesystemReadings) -> Presence {
        match readings.usage.get().map(|usage| &usage.filesystem) {
            Some(Filesystem::Bcachefs(space))
                if space.snapshot_deletion == SnapshotDeletion::Running =>
            {
                Presence::Listed
            }
            Some(_) | None => Presence::Unlisted,
        }
    }

    pub fn sections(&self, readings: &FilesystemReadings) -> Vec<Section> {
        readings
            .usage
            .hover_card_with(SnapshotDeletionIndicator::hover_card())
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::Trash(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        readings: &'node FilesystemReadings,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(&readings.usage)
            .unlisted_while_missing()
            .view(config, |_usage| match self.presence(readings) {
                Presence::Listed => panel_text(&config.theme.font, "in progress").into(),
                Presence::Unlisted => Space::new().into(),
            })
    }
}

impl PanelNode for SnapshotDeletionState {
    type Message = NodeStateMessage;
    type Input<'input> = FilesystemRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: FilesystemRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config, input.readings))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, input.readings))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.readings),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message).into()
    }
}
