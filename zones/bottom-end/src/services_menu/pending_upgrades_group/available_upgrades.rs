use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::badged,
    node_tree::{ChildState, IndicatorNode, SectionNode, panel_node::PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::pending_upgrade_indicators::PendingUpgradeKey,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    Source,
    host_machine_identity::fwupd_firmware_upgrades::{FirmwareUpgrade, FirmwareUpgradesSource},
};
use sottomano_toml_config::Config;

use super::{FirmwareInstallMessage, PendingUpgradesGroup, PendingUpgradesInput};

fn offered_upgrades_section(upgrades: &[FirmwareUpgrade]) -> SectionBody {
    if upgrades.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no firmware upgrades offered".into()),
        };
    }
    SectionBody::from(dictionary_table([LabeledValue::new(
        PendingUpgradeKey::FirmwareUpgrades.title(),
        Quantity::count(upgrades.len()),
    )]))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AvailableUpgradesSection {
    Offered,
}

pub struct AvailableUpgrades {
    pub state: ChildState,
    pub sections: BTreeMap<AvailableUpgradesSection, SectionNode<AvailableUpgrades>>,
}

impl Default for AvailableUpgrades {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                AvailableUpgradesSection::Offered,
                SectionNode::<AvailableUpgrades>::listed(
                    FirmwareUpgradesSource::NAME,
                    |_node, input, _config, _clock| {
                        input
                            .firmware
                            .section(|upgrades| offered_upgrades_section(upgrades))
                    },
                ),
            )]),
        }
    }
}

impl Display for AvailableUpgrades {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        PendingUpgradeKey::AvailableUpgrades.fmt(formatter)
    }
}

impl Index<AvailableUpgradesSection> for AvailableUpgrades {
    type Output = SectionNode<AvailableUpgrades>;

    fn index(&self, section: AvailableUpgradesSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AvailableUpgrades {
    type ChildKey = AvailableUpgradesSection;
    type Child = SectionNode<AvailableUpgrades>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PendingUpgradesInput<'parent>;
    type Message = FirmwareInstallMessage;

    fn child_keys(&self) -> impl Iterator<Item = AvailableUpgradesSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PendingUpgradesGroup> for AvailableUpgrades {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: PendingUpgradesInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, FirmwareInstallMessage> {
        IconGlyph::from(Phosphor::ArrowCircleUp(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn pinned_view<'node>(
        &'node self,
        input: PendingUpgradesInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, FirmwareInstallMessage> {
        badged(
            config,
            self.icon(input, config, clock),
            input.badge(),
            self.state
                .indicator()
                .recovery
                .shown_look(StatusLook::default(), clock),
        )
    }
}
