use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::host_machine_identity::fwupd_firmware_upgrades::FirmwareUpgrade;
use sottomano_toml_config::Config;

use super::firmware_upgrades;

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
    type FromParent<'parent> = &'parent SubscribedSnapshot<Vec<FirmwareUpgrade>>;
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
            IconGlyph::from(Phosphor::ArrowCircleUp(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(Space::new())
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(badged(
                config,
                icon_view(config),
                self.badge(from_parent),
                StatusLook::default(),
            ))
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Space::new().into(),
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

impl CardedNode for AvailableUpgrades {
    fn name(&self) -> NodeName {
        NodeName::fixed(AVAILABLE_UPGRADES_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let firmware = from_parent;
        self.gestures(config, from_parent)
            .hover_card([firmware.section(|upgrades| {
                if upgrades.is_empty() {
                    return SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph("no firmware upgrades offered".into()),
                    };
                }
                SectionBody::from(dictionary_table([LabeledValue::new(
                    firmware_upgrades::LABEL,
                    Quantity::count(upgrades.len()),
                )]))
            })])
    }
}
