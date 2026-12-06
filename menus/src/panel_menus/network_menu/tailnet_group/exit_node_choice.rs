use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    SnapshotSource,
    network_connectivity::{
        tailscale_exit_nodes::{
            ExitNodeChoices, ExitNodeControl, ExitNodeLanAccess, ExitNodeOption,
            ExitNodeReachability, TailscaleExitNodes,
        },
        tailscale_status::ExitNodeUse,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{TAILSCALE_EXIT_NODES_GLYPH, TailnetGroup, TailnetInteraction, TailnetMessage};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{
        Absence, ErasedIndicator, ErasedNode, Held, Indicator, PanelNode, Presence, Press, Refresh,
    },
    toggle_control::SwitchPosition,
};

const OFFERING_BLOCKS_USE_TEXT: &str = "stop offering this machine as an exit node first";

fn lan_access_entry(exit_node_choices: &ExitNodeChoices) -> LabeledValue {
    LabeledValue::new(
        "Local network",
        match exit_node_choices.lan_access {
            ExitNodeLanAccess::Allowed => "stays reachable through an exit node",
            ExitNodeLanAccess::Blocked => "unreachable through an exit node",
        },
    )
}

pub(super) struct ExitNodeChoiceIndicator<'view> {
    pub(super) exit_node_option: &'view ExitNodeOption,
    pub(super) exit_node_choices: &'view ExitNodeChoices,
}

impl ExitNodeChoiceIndicator<'_> {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        let reachability_entry = match self.exit_node_option.reachability {
            ExitNodeReachability::Online => LabeledValue::new("State", "online"),
            ExitNodeReachability::OfflineSince(last_seen) => {
                LabeledValue::new("Last seen", ValueCell::RelativeMoment(last_seen))
            }
            ExitNodeReachability::OfflineNeverSeen => LabeledValue::new("State", "offline"),
        };
        let blocked_entry = matches!(
            self.exit_node_choices
                .control_for_option(self.exit_node_option),
            ExitNodeControl::BlockedByOffering
        )
        .then(|| LabeledValue::new("Blocked", OFFERING_BLOCKS_USE_TEXT).level(Severity::Warning));
        vec![Section::new(
            "Status",
            dictionary_table(
                [
                    LabeledValue::new("Exit node", self.exit_node_option.name.as_str()),
                    LabeledValue::new("IP", self.exit_node_option.ip.as_str()),
                    reachability_entry,
                    LabeledValue::new(
                        "In use",
                        match self.exit_node_option.node_use {
                            ExitNodeUse::InUse => "yes",
                            ExitNodeUse::Unused => "no",
                        },
                    ),
                    lan_access_entry(self.exit_node_choices),
                ]
                .into_iter()
                .chain(blocked_entry),
            ),
        )]
    }
}

pub(super) struct ExitNodeLanAccessIndicator<'view> {
    pub(super) exit_node_choices: &'view ExitNodeChoices,
}

impl ExitNodeLanAccessIndicator<'_> {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Status",
            dictionary_table([lan_access_entry(self.exit_node_choices)]),
        )]
    }
}

impl TailnetGroup {
    pub(super) fn running_exit_node_choices(&self) -> Option<&ExitNodeChoices> {
        match self.tailscale_exit_nodes.get()? {
            TailscaleExitNodes::Running(exit_node_choices) => Some(exit_node_choices),
            TailscaleExitNodes::NotRunning => None,
        }
    }
}

pub struct ExitNodeChoice<'model> {
    pub tailnet_group: &'model TailnetGroup,
    pub exit_node_option: &'model ExitNodeOption,
    pub exit_node_choices: &'model ExitNodeChoices,
}

impl<'model> PanelNode<'model> for ExitNodeChoice<'model> {
    type Message = TailnetMessage;
    type Interaction = TailnetInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(format!("Exit via {}", self.exit_node_option.name).into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::SignOut(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.tailnet_group.tailscale_exit_nodes.hover_card_with(
            ExitNodeChoiceIndicator {
                exit_node_option: self.exit_node_option,
                exit_node_choices: self.exit_node_choices,
            }
            .hover_card(),
        )
    }
}

impl<'model> Indicator<'model> for ExitNodeChoice<'model> {
    type Reading = TailscaleExitNodes;

    fn reading(&self) -> Held<'model, TailscaleExitNodes> {
        Held::from(&self.tailnet_group.tailscale_exit_nodes)
    }

    fn readout(
        &self,
        _exit_nodes: &'model TailscaleExitNodes,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match self
                .exit_node_choices
                .control_for_option(self.exit_node_option)
            {
                ExitNodeControl::Switchable(_) => ReadoutLabel::Unlabeled,
                ExitNodeControl::BlockedByOffering => ReadoutLabel::Labeled("blocked".to_owned()),
                ExitNodeControl::Offline => ReadoutLabel::Labeled("offline".to_owned()),
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        _exit_nodes: &'model TailscaleExitNodes,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            Cow::from(&self.name()),
            StatusLook::from(SwitchPosition::from(self.exit_node_option.node_use)),
        )
    }

    fn pressed(
        &self,
        _exit_nodes: &'model TailscaleExitNodes,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, TailnetInteraction> {
        match (
            gesture,
            self.exit_node_choices
                .control_for_option(self.exit_node_option),
        ) {
            (MouseGesture::LeftClick, ExitNodeControl::Switchable(exit_routing_switch)) => {
                Press::Switches {
                    position: self.exit_node_option.node_use.into(),
                    does: match self.exit_node_option.node_use {
                        ExitNodeUse::InUse => "stop using the exit node",
                        ExitNodeUse::Unused => "use the exit node",
                    },
                    interaction: TailnetInteraction::SwitchExitRouting(exit_routing_switch),
                }
            }
            _ => Press::Inert,
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<TailnetMessage, TailnetInteraction> {
        Refresh::Interaction(TailnetInteraction::Refresh)
    }
}

pub struct ExitLanAccess<'model> {
    pub tailnet_group: &'model TailnetGroup,
    pub exit_node_choices: &'model ExitNodeChoices,
}

impl<'model> PanelNode<'model> for ExitLanAccess<'model> {
    type Message = TailnetMessage;
    type Interaction = TailnetInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("LAN while exiting")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::HouseLine(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.tailnet_group.tailscale_exit_nodes.hover_card_with(
            ExitNodeLanAccessIndicator {
                exit_node_choices: self.exit_node_choices,
            }
            .hover_card(),
        )
    }
}

impl<'model> Indicator<'model> for ExitLanAccess<'model> {
    type Reading = TailscaleExitNodes;

    fn reading(&self) -> Held<'model, TailscaleExitNodes> {
        Held::from(&self.tailnet_group.tailscale_exit_nodes)
    }

    fn alert(
        &self,
        _exit_nodes: &'model TailscaleExitNodes,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            "LAN while exiting",
            StatusLook::from(SwitchPosition::from(self.exit_node_choices.lan_access)),
        )
    }

    fn pressed(
        &self,
        _exit_nodes: &'model TailscaleExitNodes,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, TailnetInteraction> {
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: self.exit_node_choices.lan_access.into(),
                does: match self.exit_node_choices.lan_access {
                    ExitNodeLanAccess::Allowed => "cut local network access through exit nodes",
                    ExitNodeLanAccess::Blocked => "keep local network access through exit nodes",
                },
                interaction: TailnetInteraction::SwitchExitRouting(
                    self.exit_node_choices.lan_access_switch(),
                ),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<TailnetMessage, TailnetInteraction> {
        Refresh::Interaction(TailnetInteraction::Refresh)
    }
}

pub struct ExitNodesProblem<'model> {
    pub tailnet_group: &'model TailnetGroup,
}

impl<'model> PanelNode<'model> for ExitNodesProblem<'model> {
    type Message = TailnetMessage;
    type Interaction = TailnetInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(TailscaleExitNodes::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(TAILSCALE_EXIT_NODES_GLYPH.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.tailnet_group
            .tailscale_exit_nodes
            .sections_described_by(|_| Vec::new())
    }
}

impl<'model> Indicator<'model> for ExitNodesProblem<'model> {
    type Reading = TailscaleExitNodes;

    fn reading(&self) -> Held<'model, TailscaleExitNodes> {
        match self.tailnet_group.tailscale_exit_nodes.failure() {
            Some(failure) => Held::from(failure),
            None => Held::Absent(Absence {
                status_look: StatusLook::default(),
                presence: Presence::Unlisted,
            }),
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<TailnetMessage, TailnetInteraction> {
        Refresh::Interaction(TailnetInteraction::Refresh)
    }
}

pub(super) fn exit_node_nodes(tailnet_group: &TailnetGroup) -> Vec<ErasedNode<'_>> {
    let Some(exit_node_choices) = tailnet_group.running_exit_node_choices() else {
        return vec![ErasedIndicator(ExitNodesProblem { tailnet_group }).into()];
    };
    let lan_access = (!exit_node_choices.options.is_empty()).then(|| {
        ErasedIndicator(ExitLanAccess {
            tailnet_group,
            exit_node_choices,
        })
        .into()
    });
    exit_node_choices
        .options
        .iter()
        .map(|exit_node_option| {
            ErasedIndicator(ExitNodeChoice {
                tailnet_group,
                exit_node_option,
                exit_node_choices,
            })
            .into()
        })
        .chain(lan_access)
        .chain([ErasedIndicator(ExitNodesProblem { tailnet_group }).into()])
        .collect()
}
