use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, NodeValue, PowerGlyph,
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
        value_cells::{LabeledValue, ValueCell},
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        tailscale_exit_nodes::{
            ExitNodeControl, ExitNodeOption, ExitNodeReachability, ExitRoutingSwitch,
            TailscaleExitNodesSource,
        },
        tailscale_status::ExitNodeUse,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    TailnetGroup, TailnetIndicatorMessage, TailnetInput,
    exit_lan_access::{lan_access_entry, running_exit_node_choices},
    tailnet_presses::TailnetPress,
};
use crate::network_menu::tailnet_group::TailscaleExitNodes;

const OFFERING_BLOCKS_USE_TEXT: &str = "stop offering this machine as an exit node first";

pub struct ExitNodeChoice {
    pub state: ChildState,
    pub option: ExitNodeOption,
    pub sections: BTreeMap<ExitNodeChoiceSection, SectionNode<ExitNodeChoice>>,
    pub press_states: PressStates<ExitNodeChoice, SwitchPosition>,
}

impl ExitNodeChoice {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::SignOut(Weight::Regular).into()
    }

    pub(crate) fn listed_sections() -> BTreeMap<ExitNodeChoiceSection, SectionNode<ExitNodeChoice>>
    {
        BTreeMap::from([(
            ExitNodeChoiceSection::Status,
            SectionNode::<ExitNodeChoice>::listed(
                TailscaleExitNodesSource::NAME,
                |node, input, _config, _clock| {
                    input
                        .exit_nodes
                        .section(|exit_nodes| node.status_section(exit_nodes))
                },
            ),
        )])
    }

    pub(crate) fn listed_presses() -> PressStates<ExitNodeChoice, SwitchPosition> {
        PressStates::<ExitNodeChoice, SwitchPosition>::switched(
            ExitNodeChoice::use_position,
            SwitchPressTexts {
                turns_on: "use the exit node",
                turns_off: "stop using the exit node",
            },
            |node, position, _input, _config| GestureResponse::Switches {
                position,
                message: TailnetIndicatorMessage::Press(match position {
                    SwitchPosition::On => {
                        TailnetPress::SwitchExitRouting(ExitRoutingSwitch::StopUsingExitNode)
                    }
                    SwitchPosition::Off => {
                        TailnetPress::SwitchExitRouting(ExitRoutingSwitch::UseExitNode {
                            ip: node.option.ip.clone(),
                        })
                    }
                }),
            },
        )
    }
}

impl ExitNodeChoice {
    fn status_section(&self, exit_nodes: &TailscaleExitNodes) -> SectionBody {
        let TailscaleExitNodes::Running(exit_node_choices) = exit_nodes else {
            return SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("Tailscale is not running".into()),
            };
        };
        let reachability_entry = match self.option.reachability {
            ExitNodeReachability::Online => LabeledValue::new("State", "online"),
            ExitNodeReachability::OfflineSince(last_seen) => {
                LabeledValue::new("Last seen", ValueCell::RelativeMoment(last_seen))
            }
            ExitNodeReachability::OfflineNeverSeen => LabeledValue::new("State", "offline"),
        };
        let blocked_entry = match exit_node_choices.control_for_option(&self.option) {
            ExitNodeControl::BlockedByOffering => vec![
                LabeledValue::new("Blocked", OFFERING_BLOCKS_USE_TEXT).level(Severity::Warning),
            ],
            ExitNodeControl::Switchable(_) | ExitNodeControl::Offline => Vec::new(),
        };
        SectionBody::from(dictionary_table(
            [
                LabeledValue::new("Exit node", self.option.name.as_str()),
                LabeledValue::new("IP", self.option.ip.as_str()),
                reachability_entry,
                LabeledValue::new(
                    "In use",
                    match self.option.node_use {
                        ExitNodeUse::InUse => "yes",
                        ExitNodeUse::Unused => "no",
                    },
                ),
                lan_access_entry(exit_node_choices),
            ]
            .into_iter()
            .chain(blocked_entry),
        ))
    }

    fn use_position(&self, input: TailnetInput<'_>) -> PressOffer<SwitchPosition> {
        let Some(exit_node_choices) = running_exit_node_choices(input.exit_nodes) else {
            return PressOffer::Unoffered;
        };
        match exit_node_choices.control_for_option(&self.option) {
            ExitNodeControl::Switchable(_) => {
                PressOffer::Offered(SwitchPosition::from(self.option.node_use))
            }
            ExitNodeControl::BlockedByOffering | ExitNodeControl::Offline => PressOffer::Unoffered,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExitNodeChoiceSection {
    Status,
}

impl From<ExitNodeOption> for ExitNodeChoice {
    fn from(option: ExitNodeOption) -> Self {
        Self {
            state: ChildState::default(),
            option,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl Display for ExitNodeChoice {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "Exit via {}", self.option.name)
    }
}

impl Index<ExitNodeChoiceSection> for ExitNodeChoice {
    type Output = SectionNode<ExitNodeChoice>;

    fn index(&self, section: ExitNodeChoiceSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ExitNodeChoice {
    type ChildKey = ExitNodeChoiceSection;
    type Child = SectionNode<ExitNodeChoice>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = TailnetInput<'parent>;
    type Message = TailnetIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ExitNodeChoiceSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<TailnetGroup> for ExitNodeChoice {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        _input: TailnetInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, TailnetIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            StatusLook::from(SwitchPosition::from(self.option.node_use)),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: TailnetInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, TailnetIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(input.exit_nodes).view(config, |_| {
            let Some(exit_node_choices) = running_exit_node_choices(input.exit_nodes) else {
                return Space::new().into();
            };
            match exit_node_choices.control_for_option(&self.option) {
                ExitNodeControl::Switchable(_) => {
                    PowerGlyph::Switch(SwitchPosition::from(self.option.node_use)).view(config)
                }
                ExitNodeControl::BlockedByOffering => {
                    panel_text(&config.theme.font, "blocked").into()
                }
                ExitNodeControl::Offline => panel_text(&config.theme.font, "offline").into(),
            }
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
