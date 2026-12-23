use std::{collections::BTreeMap, mem::take};

use iced::{
    Element,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage,
    PanelNode, PinState, Presence, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::{
    Source, network_connectivity::tailscale_exit_nodes::TailscaleExitNodesSource,
};
use sottomano_toml_config::Config;

use super::{
    exit_lan_access::{ExitLanAccess, running_exit_node_choices},
    exit_node_choice::ExitNodeChoice,
    exit_nodes_problem::ExitNodesProblem,
    tailnet_presses::TailnetRowMessage,
};

pub struct ExitNodeRows {
    pub choices: BTreeMap<String, ExitNodeChoice>,
    pub lan_access: ExitLanAccess,
    pub problem: ExitNodesProblem,
    pub restored: RestoredStates,
}

#[derive(Debug, Clone)]
pub enum ExitNodeRowsMessage {
    Choice(String, TailnetRowMessage),
    LanAccess(TailnetRowMessage),
    Problem(NodeStateMessage),
    EveryRow(NodeStateMessage),
}

fn choice_action(
    option_name: &str,
    action: NodeAction<TailnetRowMessage>,
) -> NodeAction<ExitNodeRowsMessage> {
    let option_name = option_name.to_owned();
    action.map(move |message| ExitNodeRowsMessage::Choice(option_name.clone(), message))
}

impl ExitNodeRows {
    #[must_use]
    pub fn new(group_state: &GroupState) -> Self {
        Self {
            choices: BTreeMap::new(),
            lan_access: ExitLanAccess {
                state: IndicatorState::from(
                    group_state.row_key(&NodeName::fixed(ExitLanAccess::NAME)),
                ),
            },
            problem: ExitNodesProblem {
                state: IndicatorState::from(
                    group_state.row_key(&NodeName::fixed(TailscaleExitNodesSource::NAME)),
                ),
            },
            restored: RestoredStates::Unrestored,
        }
    }

    pub fn liveness(&self, group_state: &GroupState) -> impl Iterator<Item = Liveness> {
        self.choices
            .values()
            .map(|choice| choice.state.liveness(group_state))
            .chain([
                self.lan_access.state.liveness(group_state),
                self.problem.state.liveness(group_state),
            ])
    }

    pub fn reconcile(
        &mut self,
        exit_nodes: &LatestSourceValue<TailscaleExitNodesSource>,
        group_state: &GroupState,
    ) {
        let options = running_exit_node_choices(exit_nodes)
            .map(|exit_node_choices| exit_node_choices.options.as_slice())
            .unwrap_or_default();
        let mut previous = take(&mut self.choices);
        self.choices = options
            .iter()
            .map(|option| {
                let choice = if let Some(mut kept) = previous.remove(&option.name) {
                    kept.option = option.clone();
                    kept
                } else {
                    let mut state = IndicatorState::from(
                        group_state.row_key(&ExitNodeChoice::row_name(option)),
                    );
                    self.restored.prepare(&mut state);
                    ExitNodeChoice {
                        state,
                        option: option.clone(),
                    }
                };
                (option.name.clone(), choice)
            })
            .collect();
    }

    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        row: &NodeName,
        exit_nodes: &LatestSourceValue<TailscaleExitNodesSource>,
        clock: Clock,
        group_state: &GroupState,
    ) -> Option<HoverCard> {
        let input = exit_nodes;
        match row {
            name if *name == self.lan_access.name() => {
                Some(
                    self.lan_access
                        .hover_card(config, clock, input, group_state),
                )
            }
            name if *name == self.problem.name() => {
                Some(self.problem.hover_card(config, clock, input, group_state))
            }
            name => self
                .choices
                .values()
                .find(|choice| choice.name() == *name)
                .map(|choice| choice.hover_card(config, clock, input, group_state)),
        }
    }

    #[must_use]
    pub fn presence_of_problem(
        &self,
        exit_nodes: &LatestSourceValue<TailscaleExitNodesSource>,
    ) -> Presence {
        match exit_nodes.failure() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    #[must_use]
    pub fn presence_of_lan_access(
        &self,
        exit_nodes: &LatestSourceValue<TailscaleExitNodesSource>,
    ) -> Presence {
        match running_exit_node_choices(exit_nodes) {
            Some(exit_node_choices) if !exit_node_choices.options.is_empty() => Presence::Listed,
            Some(_) | None => Presence::Unlisted,
        }
    }
}

impl ExitNodeRows {
    pub fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: &'node LatestSourceValue<TailscaleExitNodesSource>,
        placement: DrawPlacement,
        placed: impl Fn(&IndicatorState, Element<'node, ExitNodeRowsMessage>) -> Placed,
        group_state: &'node GroupState,
    ) -> Vec<Placed> {
        let shown = |state: &IndicatorState| match placement {
            DrawPlacement::PanelItem => state.effective_pin(group_state) == PinState::Pinned,
            DrawPlacement::MenuRow(_) | DrawPlacement::MenuHeader(_) | DrawPlacement::Handle(_) => {
                true
            }
        };
        let lan_access_row = (self.presence_of_lan_access(input) == Presence::Listed
            && shown(&self.lan_access.state))
        .then(|| {
            placed(
                &self.lan_access.state,
                self.lan_access
                    .view(config, clock, placement, input, group_state)
                    .map(ExitNodeRowsMessage::LanAccess),
            )
        });
        let problem_row = (self.presence_of_problem(input) == Presence::Listed
            && shown(&self.problem.state))
        .then(|| {
            placed(
                &self.problem.state,
                self.problem
                    .view(config, clock, placement, input, group_state)
                    .map(ExitNodeRowsMessage::Problem),
            )
        });
        self.choices
            .iter()
            .filter(|(_, choice)| shown(&choice.state))
            .map(|(option_name, choice)| {
                placed(
                    &choice.state,
                    choice
                        .view(config, clock, placement, input, group_state)
                        .map(move |message| {
                            ExitNodeRowsMessage::Choice(option_name.clone(), message)
                        }),
                )
            })
            .chain(lan_access_row)
            .chain(problem_row)
            .collect()
    }
}

impl PanelNode for ExitNodeRows {
    type Message = ExitNodeRowsMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<TailscaleExitNodesSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ExitNodeRowsMessage> {
        let rows = self.placed_rows(
            config,
            clock,
            from_parent,
            placement,
            |_row_state, element| element,
            parent_state,
        );
        match placement {
            DrawPlacement::PanelItem => Row::with_children(rows).into(),
            DrawPlacement::MenuRow(_) | DrawPlacement::MenuHeader(_) | DrawPlacement::Handle(_) => {
                Column::with_children(rows).into()
            }
        }
    }

    fn update(
        &mut self,
        message: ExitNodeRowsMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ExitNodeRowsMessage> {
        match message {
            ExitNodeRowsMessage::Choice(option_name, message) => {
                let Some(choice) = self.choices.get_mut(&option_name) else {
                    return NodeAction::None;
                };
                choice_action(
                    &option_name,
                    choice.update(message, config, clock, parent_state),
                )
            }
            ExitNodeRowsMessage::LanAccess(message) => self
                .lan_access
                .update(message, config, clock, parent_state)
                .map(ExitNodeRowsMessage::LanAccess),
            ExitNodeRowsMessage::Problem(message) => self
                .problem
                .update(message, config, clock, parent_state)
                .map(ExitNodeRowsMessage::Problem),
            ExitNodeRowsMessage::EveryRow(message) => {
                self.restored.update(&message);
                NodeAction::Batch(
                    self.choices
                        .iter_mut()
                        .map(|(option_name, choice)| {
                            choice_action(
                                option_name,
                                choice.update(
                                    TailnetRowMessage::State(message.clone()),
                                    config,
                                    clock,
                                    parent_state,
                                ),
                            )
                        })
                        .chain([
                            self.lan_access
                                .update(
                                    TailnetRowMessage::State(message.clone()),
                                    config,
                                    clock,
                                    parent_state,
                                )
                                .map(ExitNodeRowsMessage::LanAccess),
                            self.problem
                                .update(message.clone(), config, clock, parent_state)
                                .map(ExitNodeRowsMessage::Problem),
                        ])
                        .collect(),
                )
            }
        }
    }
}
