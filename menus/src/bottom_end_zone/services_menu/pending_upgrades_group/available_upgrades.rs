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
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::host_machine_identity::fwupd_firmware_upgrades::FirmwareUpgrade;
use sottomano_toml_config::Config;

use super::firmware_upgrades;
use crate::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, PanelItem,
        PanelNode, PlacedReading,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub const AVAILABLE_UPGRADES_NAME: &str = "Available upgrades";

pub struct AvailableUpgrades {
    pub state: IndicatorState,
}

impl AvailableUpgrades {
    pub fn badge(&self, firmware: &SubscribedSnapshot<Vec<FirmwareUpgrade>>) -> ReadoutBadge {
        match firmware.get().map_or(0, Vec::len) {
            0 => ReadoutBadge::Unbadged,
            total => ReadoutBadge::Counted(total),
        }
    }
}

impl PanelNode for AvailableUpgrades {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, SubscribedSnapshot<Vec<FirmwareUpgrade>>>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, SubscribedSnapshot<Vec<FirmwareUpgrade>>>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::ArrowCircleUp(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(Space::new())
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(badged(
                config,
                icon_view(config),
                self.badge(input.reading),
                StatusLook::default(),
            ))
            .view(&self.state, config),
            NodePlace::Handle(_) => Space::new().into(),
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

impl HoverCarded for AvailableUpgrades {
    type CardInput<'input> = PlacedReading<'input, SubscribedSnapshot<Vec<FirmwareUpgrade>>>;

    fn name(&self) -> NodeName {
        NodeName::fixed(AVAILABLE_UPGRADES_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let firmware = input.reading;
        let sections = {
            match firmware.get().filter(|upgrades| !upgrades.is_empty()) {
                Some(upgrades) => firmware.hover_card_with(vec![Section::new(
                    "Count",
                    dictionary_table([LabeledValue::new(
                        firmware_upgrades::LABEL,
                        Quantity::count(upgrades.len()),
                    )]),
                )]),
                None => firmware.hover_card_with(Vec::new()),
            }
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
