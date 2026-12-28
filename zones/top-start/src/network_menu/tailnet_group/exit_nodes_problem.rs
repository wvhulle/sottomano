use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, MissingCause, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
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
use sottomano_system_readings::{
    Source,
    network_connectivity::tailscale_exit_nodes::{TailscaleExitNodes, TailscaleExitNodesSource},
};
use sottomano_toml_config::Config;

use super::{TailnetGroup, TailnetIndicatorMessage, TailnetInput};

fn exit_node_count_section(exit_nodes: &TailscaleExitNodes) -> SectionBody {
    match exit_nodes {
        TailscaleExitNodes::Running(exit_node_choices) => {
            SectionBody::from(dictionary_table([LabeledValue::new(
                "Exit nodes offered",
                Quantity::count(exit_node_choices.options.len()),
            )]))
        }
        TailscaleExitNodes::NotRunning => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("Tailscale is not running".into()),
        },
    }
}

pub struct ExitNodesProblem {
    pub state: ChildState,
    pub sections: BTreeMap<ExitNodesProblemSection, SectionNode<ExitNodesProblem>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExitNodesProblemSection {
    ExitNodes,
}

impl Default for ExitNodesProblem {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                ExitNodesProblemSection::ExitNodes,
                SectionNode::<ExitNodesProblem>::listed(
                    TailscaleExitNodesSource::NAME,
                    |_node, input, _config, _clock| {
                        input.exit_nodes.section(exit_node_count_section)
                    },
                ),
            )]),
        }
    }
}

impl Display for ExitNodesProblem {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(TailscaleExitNodesSource::NAME)
    }
}

impl Index<ExitNodesProblemSection> for ExitNodesProblem {
    type Output = SectionNode<ExitNodesProblem>;

    fn index(&self, section: ExitNodesProblemSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ExitNodesProblem {
    type ChildKey = ExitNodesProblemSection;
    type Child = SectionNode<ExitNodesProblem>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = TailnetInput<'parent>;
    type Message = TailnetIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ExitNodesProblemSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<TailnetGroup> for ExitNodesProblem {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: TailnetInput<'_>, _clock: Clock) -> Presence {
        match input.exit_nodes.failure() {
            Some(_read_failure) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: TailnetInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, TailnetIndicatorMessage> {
        IconGlyph::from(Phosphor::SignOut(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: TailnetInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, TailnetIndicatorMessage> {
        ControlledValue::Uncontrolled(match input.exit_nodes.failure() {
            Some(_read_failure) => NodeValue::<()>::Missing(MissingCause::Failed)
                .view(config, |()| Space::new().into()),
            None => Space::new().into(),
        })
    }
}
