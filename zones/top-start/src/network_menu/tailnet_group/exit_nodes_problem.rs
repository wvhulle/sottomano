use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    IndexedIndicator, IndicatorNode, IndicatorState, MissingCause, NodeValue, Presence,
    PressStates, SectionNode,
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

pub struct ExitNodesProblem;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExitNodesProblemSection {
    ExitNodes,
}

pub fn exit_nodes_problem_indicator()
-> IndexedIndicator<ExitNodesProblem, ExitNodesProblemSection, (), TailnetGroup> {
    IndexedIndicator {
        node: ExitNodesProblem,
        sections: BTreeMap::from([(
            ExitNodesProblemSection::ExitNodes,
            SectionNode::<ExitNodesProblem, TailnetGroup>::listed(
                TailscaleExitNodesSource::NAME,
                |_node, input, _config, _clock| input.exit_nodes.section(exit_node_count_section),
            ),
        )]),
        press_states: PressStates::default(),
    }
}

impl Display for ExitNodesProblem {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(TailscaleExitNodesSource::NAME)
    }
}

impl IndicatorNode<TailnetGroup> for ExitNodesProblem {
    fn presence(&self, input: TailnetInput<'_>) -> Presence {
        match input.exit_nodes.failure() {
            Some(_read_failure) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: TailnetInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, TailnetIndicatorMessage> {
        IconGlyph::from(Phosphor::SignOut(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: TailnetInput<'node>,
        _state: &IndicatorState,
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
