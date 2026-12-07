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

use super::mounted_filesystem_group::FilesystemReadings;
use crate::group_indicators::node_tree::{
    HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
    PanelItem, PanelNode, PlacedReading, Presence,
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
    type Input<'input> = PlacedReading<'input, FilesystemReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, FilesystemReadings>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Trash(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config))
                .value(self.value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.reading),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for SnapshotDeletionState {
    type CardInput<'input> = PlacedReading<'input, FilesystemReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(SNAPSHOT_DELETION_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            readings
                .usage
                .hover_card_with(SnapshotDeletionIndicator::hover_card())
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
