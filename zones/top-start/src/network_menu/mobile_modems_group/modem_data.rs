use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode,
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
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::network_connectivity::modem_manager_mobile::BearerTraffic;
use sottomano_toml_config::Config;

use super::mobile_modem::{MobileModemGroup, MobileModemInput, ModemIndicatorMessage};

fn transferred_section(traffic: &BearerTraffic) -> SectionBody {
    match *traffic {
        BearerTraffic::Counted { received, sent } => SectionBody::from(dictionary_table([
            LabeledValue::new("Received (RX)", Quantity::size(received)),
            LabeledValue::new("Sent (TX)", Quantity::size(sent)),
        ])),
        BearerTraffic::Uncounted => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("not reported".into()),
        },
    }
}

pub struct ModemData {
    pub state: ChildState,
    pub sections: BTreeMap<ModemDataSection, SectionNode<ModemData>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModemDataSection {
    Transferred,
}

impl Default for ModemData {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                ModemDataSection::Transferred,
                SectionNode::<ModemData>::listed("Transferred", |_node, input, _config, _clock| {
                    input
                        .discovery
                        .section(|_| transferred_section(&input.modem.traffic))
                }),
            )]),
        }
    }
}

impl Display for ModemData {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Mobile data")
    }
}

impl Index<ModemDataSection> for ModemData {
    type Output = SectionNode<ModemData>;

    fn index(&self, section: ModemDataSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ModemData {
    type ChildKey = ModemDataSection;
    type Child = SectionNode<ModemData>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MobileModemInput<'parent>;
    type Message = ModemIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ModemDataSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MobileModemGroup> for ModemData {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: MobileModemInput<'_>, _clock: Clock) -> Presence {
        match input.modem.traffic {
            BearerTraffic::Counted { .. } => Presence::Listed,
            BearerTraffic::Uncounted => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: MobileModemInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ModemIndicatorMessage> {
        IconGlyph::from(Phosphor::ArrowsDownUp(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }
}
