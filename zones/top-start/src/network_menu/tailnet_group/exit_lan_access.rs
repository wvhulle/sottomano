use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, NodeValue, PowerGlyph, Presence,
        PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    network_connectivity::tailscale_exit_nodes::{
        ExitNodeChoices, ExitNodeLanAccess, ExitRoutingSwitch, TailscaleExitNodes,
        TailscaleExitNodesSource,
    },
};
use sottomano_toml_config::Config;

use super::{TailnetGroup, TailnetIndicatorMessage, TailnetInput, tailnet_presses::TailnetPress};

pub fn lan_access_entry(exit_node_choices: &ExitNodeChoices) -> LabeledValue {
    LabeledValue::new(
        "Local network",
        match exit_node_choices.lan_access {
            ExitNodeLanAccess::Allowed => "stays reachable through an exit node",
            ExitNodeLanAccess::Blocked => "unreachable through an exit node",
        },
    )
}

pub fn running_exit_node_choices(
    exit_nodes: &LatestSourceValue<TailscaleExitNodesSource>,
) -> Option<&ExitNodeChoices> {
    match exit_nodes.get()? {
        TailscaleExitNodes::Running(exit_node_choices) => Some(exit_node_choices),
        TailscaleExitNodes::NotRunning => None,
    }
}

fn lan_access_section(exit_nodes: &TailscaleExitNodes) -> SectionBody {
    match exit_nodes {
        TailscaleExitNodes::Running(exit_node_choices) => {
            SectionBody::from(dictionary_table([lan_access_entry(exit_node_choices)]))
        }
        TailscaleExitNodes::NotRunning => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("Tailscale is not running".into()),
        },
    }
}

fn lan_access_position(input: TailnetInput<'_>) -> PressOffer<SwitchPosition> {
    match running_exit_node_choices(input.exit_nodes) {
        Some(exit_node_choices) => {
            PressOffer::Offered(SwitchPosition::from(exit_node_choices.lan_access))
        }
        None => PressOffer::Unoffered,
    }
}

pub struct ExitLanAccess {
    pub state: ChildState,
    pub sections: BTreeMap<ExitLanAccessSection, SectionNode<ExitLanAccess>>,
    pub press_states: PressStates<ExitLanAccess, SwitchPosition>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExitLanAccessSection {
    LocalNetwork,
}

impl Default for ExitLanAccess {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                ExitLanAccessSection::LocalNetwork,
                SectionNode::<ExitLanAccess>::listed(
                    TailscaleExitNodesSource::NAME,
                    |_node, input, _config, _clock| input.exit_nodes.section(lan_access_section),
                ),
            )]),
            press_states: PressStates::<ExitLanAccess, SwitchPosition>::switched(
                |_node, input| lan_access_position(input),
                SwitchPressTexts {
                    turns_on: "keep local network access through exit nodes",
                    turns_off: "cut local network access through exit nodes",
                },
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: TailnetIndicatorMessage::Press(match position {
                        SwitchPosition::On => {
                            TailnetPress::SwitchExitRouting(ExitRoutingSwitch::BlockLanAccess)
                        }
                        SwitchPosition::Off => {
                            TailnetPress::SwitchExitRouting(ExitRoutingSwitch::AllowLanAccess)
                        }
                    }),
                },
            ),
        }
    }
}

impl Display for ExitLanAccess {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("LAN while exiting")
    }
}

impl Index<ExitLanAccessSection> for ExitLanAccess {
    type Output = SectionNode<ExitLanAccess>;

    fn index(&self, section: ExitLanAccessSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ExitLanAccess {
    type ChildKey = ExitLanAccessSection;
    type Child = SectionNode<ExitLanAccess>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = TailnetInput<'parent>;
    type Message = TailnetIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ExitLanAccessSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<TailnetGroup> for ExitLanAccess {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: TailnetInput<'_>, _clock: Clock) -> Presence {
        match running_exit_node_choices(input.exit_nodes) {
            Some(exit_node_choices) if !exit_node_choices.options.is_empty() => Presence::Listed,
            Some(_) | None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::HouseLine(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: TailnetInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, TailnetIndicatorMessage> {
        let look = match lan_access_position(input) {
            PressOffer::Offered(position) => StatusLook::from(position),
            PressOffer::Unoffered => StatusLook::default(),
        };
        status_glyph(self.node_glyph(), look, config.theme.font.icon_size_px)
    }

    fn value<'node>(
        &'node self,
        input: TailnetInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, TailnetIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(input.exit_nodes).view(config, |_| {
            match lan_access_position(input) {
                PressOffer::Offered(position) => PowerGlyph::Switch(position),
                PressOffer::Unoffered => PowerGlyph::Absent,
            }
            .view(config)
        }))
    }

    fn gestures<'node>(
        &'node self,
        input: TailnetInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, TailnetIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
