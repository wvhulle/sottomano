use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{
    Alignment, Element,
    widget::{Column, Space, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    AlertDeclaration, CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction,
    NodeStateMessage, PanelNode, PinState, Presence, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, latest_source_value::LatestSourceValue},
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_system_readings::weather::open_meteo_pollen::{
    Allergen, AllergenConcentration, PollenForecastSource,
};
use sottomano_toml_config::Config;

use super::pollen::{AllergenLevel, allergen_alert};

pub struct AllergenLevels {
    pub group: IndicatorGroupIdentity,
    pub levels: Vec<AllergenLevel>,
    pub restored: RestoredStates,
}

#[derive(Debug, Clone)]
pub enum AllergenLevelsMessage {
    Airborne(Vec<AllergenConcentration>),
    Instance(Allergen, NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AllergenLevelsMessage {
    fn from(message: NodeStateMessage) -> Self {
        AllergenLevelsMessage::State(message)
    }
}

fn instance_message(
    allergen: Allergen,
) -> impl Fn(NodeStateMessage) -> AllergenLevelsMessage + Clone + Send + 'static {
    move |message| AllergenLevelsMessage::Instance(allergen, message)
}

impl AllergenLevels {
    #[must_use]
    pub fn new(group: IndicatorGroupIdentity) -> Self {
        Self {
            group,
            levels: Vec::new(),
            restored: RestoredStates::default(),
        }
    }

    fn airborne(
        &mut self,
        concentrations: &[AllergenConcentration],
        config: &Config,
        clock: Clock,
        group_state: &GroupState,
    ) -> NodeAction<AllergenLevelsMessage> {
        let added: Vec<AllergenLevel> = concentrations
            .iter()
            .filter(|concentration| {
                !self
                    .levels
                    .iter()
                    .any(|allergen_level| allergen_level.allergen == concentration.allergen)
            })
            .map(|concentration| {
                let mut row_state = IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..IndicatorState::from(IndicatorKey {
                        group: self.group.clone(),
                        name: (&NodeName::fixed(concentration.allergen.name())).into(),
                    })
                };
                self.restored.prepare(&mut row_state);
                AllergenLevel {
                    allergen: concentration.allergen,
                    state: row_state,
                }
            })
            .collect();
        self.levels.extend(added);
        NodeAction::Batch(
            concentrations
                .iter()
                .filter_map(|concentration| {
                    let allergen_level = self
                        .levels
                        .iter_mut()
                        .find(|allergen_level| allergen_level.allergen == concentration.allergen)?;
                    Some(
                        allergen_level
                            .state
                            .raised(
                                &allergen_alert(concentration),
                                &allergen_level.name(),
                                config,
                                clock,
                                group_state,
                            )
                            .map(instance_message(concentration.allergen)),
                    )
                })
                .collect(),
        )
    }
}

impl AllergenLevels {
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        pollen: &'node LatestSourceValue<PollenForecastSource>,
        layout: MenuRowLayout,
        group_state: &'node GroupState,
    ) -> Vec<MenuItem<'node, AllergenLevelsMessage>> {
        self.levels
            .iter()
            .filter(|allergen_level| allergen_level.presence(pollen) == Presence::Listed)
            .map(|allergen_level| {
                allergen_level.state.menu_item(
                    allergen_level
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            pollen,
                            group_state,
                        )
                        .map(instance_message(allergen_level.allergen)),
                    group_state,
                )
            })
            .collect()
    }
}

impl PanelNode for AllergenLevels {
    type Message = AllergenLevelsMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<PollenForecastSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, AllergenLevelsMessage> {
        let listed = self
            .levels
            .iter()
            .filter(|allergen_level| allergen_level.presence(from_parent) == Presence::Listed);
        match placement {
            DrawPlacement::MenuRow(_) | DrawPlacement::MenuHeader(_) => {
                let row_input = from_parent;
                Column::with_children(listed.map(|allergen_level| {
                    allergen_level
                        .view(config, clock, placement, row_input, parent_state)
                        .map(instance_message(allergen_level.allergen))
                }))
                .into()
            }
            DrawPlacement::PanelItem => {
                let row_input = from_parent;
                row(listed
                    .filter(|allergen_level| {
                        allergen_level.state.effective_pin(parent_state) == PinState::Pinned
                    })
                    .map(|allergen_level| {
                        allergen_level
                            .view(config, clock, placement, row_input, parent_state)
                            .map(instance_message(allergen_level.allergen))
                    }))
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: AllergenLevelsMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<AllergenLevelsMessage> {
        match message {
            AllergenLevelsMessage::Airborne(concentrations) => {
                self.airborne(&concentrations, config, clock, parent_state)
            }
            AllergenLevelsMessage::Instance(allergen, message) => {
                let Some(allergen_level) = self
                    .levels
                    .iter_mut()
                    .find(|allergen_level| allergen_level.allergen == allergen)
                else {
                    return NodeAction::None;
                };
                allergen_level
                    .update(message, config, clock, parent_state)
                    .map(instance_message(allergen))
            }
            AllergenLevelsMessage::State(message) => {
                self.restored.update(&message);
                NodeAction::Batch(
                    self.levels
                        .iter_mut()
                        .map(|allergen_level| {
                            allergen_level
                                .update(message.clone(), config, clock, parent_state)
                                .map(instance_message(allergen_level.allergen))
                        })
                        .collect(),
                )
            }
        }
    }
}
