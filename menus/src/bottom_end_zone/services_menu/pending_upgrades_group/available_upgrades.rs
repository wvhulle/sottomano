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

use super::{UpgradesInput, firmware_upgrades};
use crate::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode},
    subscribed_snapshot::SubscribedSnapshot,
};

pub const AVAILABLE_UPGRADES_NAME: &str = "Available upgrades";

pub struct AvailableUpgrades {
    pub state: IndicatorState,
}

impl AvailableUpgrades {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(AVAILABLE_UPGRADES_NAME)
    }

    pub fn sections(&self, firmware: &SubscribedSnapshot<Vec<FirmwareUpgrade>>) -> Vec<Section> {
        firmware.hover_card_with(vec![Section::new(
            "Count",
            dictionary_table(firmware.get().filter(|upgrades| !upgrades.is_empty()).map(
                |upgrades| {
                    LabeledValue::new(firmware_upgrades::LABEL, Quantity::count(upgrades.len()))
                },
            )),
        )])
    }

    pub fn badge(&self, firmware: &SubscribedSnapshot<Vec<FirmwareUpgrade>>) -> ReadoutBadge {
        match firmware.get().map_or(0, Vec::len) {
            0 => ReadoutBadge::Unbadged,
            total => ReadoutBadge::Counted(total),
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::ArrowCircleUp(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }
}

impl PanelNode for AvailableUpgrades {
    type Message = NodeStateMessage;
    type Input<'input> = UpgradesInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: UpgradesInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(Space::new())
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(badged(
                config,
                self.icon_view(config),
                self.badge(input.firmware),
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
        self.state.update(message).into()
    }
}
