use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{
    Alignment, Element,
    widget::{Column, Space, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::IndicatorKey,
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_system_readings::weather::open_meteo_pollen::{
    Allergen, AllergenConcentration, Pollen,
};
use sottomano_toml_config::Config;

use super::pollen::{AllergenLevel, PollenRowInput, allergen_alert};
use crate::group_indicators::{
    node_tree::{
        AlertDeclaration, GroupSetting, IndicatorState, NodeAction, NodePlace, NodeStateMessage,
        PanelNode, PinState, Presence, RestoredStates,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

#[derive(Clone, Copy)]
pub struct AllergenLevelsInput<'input> {
    pub pollen: &'input SubscribedSnapshot<Pollen>,
    pub place: NodePlace,
}

pub struct AllergenLevels {
    pub group: IndicatorGroupIdentity,
    pub levels: Vec<AllergenLevel>,
    pub restored: RestoredStates,
    pub inherited: GroupSetting,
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
            inherited: GroupSetting::default(),
        }
    }

    fn airborne(
        &mut self,
        concentrations: &[AllergenConcentration],
        config: &Config,
        clock: Clock,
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
                self.restored.prepare(&mut row_state, &self.inherited);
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
                        .iter()
                        .find(|allergen_level| allergen_level.allergen == concentration.allergen)?;
                    Some(
                        allergen_level
                            .state
                            .raised(
                                allergen_alert(concentration),
                                &allergen_level.name(),
                                config,
                                clock,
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
        pollen: &'node SubscribedSnapshot<Pollen>,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, AllergenLevelsMessage>> {
        let row_input = PollenRowInput {
            pollen,
            place: NodePlace::MenuRow(layout),
        };
        self.levels
            .iter()
            .filter(|allergen_level| allergen_level.presence(pollen) == Presence::Listed)
            .map(|allergen_level| {
                allergen_level.state.menu_item(
                    allergen_level
                        .view(config, clock, row_input)
                        .map(instance_message(allergen_level.allergen)),
                )
            })
            .collect()
    }
}

impl PanelNode for AllergenLevels {
    type Message = AllergenLevelsMessage;
    type Input<'input> = AllergenLevelsInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: AllergenLevelsInput<'node>,
    ) -> Element<'node, AllergenLevelsMessage> {
        let listed = self
            .levels
            .iter()
            .filter(|allergen_level| allergen_level.presence(input.pollen) == Presence::Listed);
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => {
                let row_input = PollenRowInput {
                    pollen: input.pollen,
                    place: NodePlace::MenuRow(layout),
                };
                Column::with_children(listed.map(|allergen_level| {
                    allergen_level
                        .view(config, clock, row_input)
                        .map(instance_message(allergen_level.allergen))
                }))
                .into()
            }
            NodePlace::PanelItem => {
                let row_input = PollenRowInput {
                    pollen: input.pollen,
                    place: NodePlace::PanelItem,
                };
                row(listed
                    .filter(|allergen_level| {
                        allergen_level.state.effective_pin() == PinState::Pinned
                    })
                    .map(|allergen_level| {
                        allergen_level
                            .view(config, clock, row_input)
                            .map(instance_message(allergen_level.allergen))
                    }))
                .align_y(Alignment::Center)
                .into()
            }
            NodePlace::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: AllergenLevelsMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AllergenLevelsMessage> {
        match message {
            AllergenLevelsMessage::Airborne(concentrations) => {
                self.airborne(&concentrations, config, clock)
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
                    .update(message, config, clock)
                    .map(instance_message(allergen))
            }
            AllergenLevelsMessage::State(message) => {
                self.restored.update(&message);
                if let NodeStateMessage::Inherit(setting) = &message {
                    self.inherited = setting.clone();
                }
                NodeAction::Batch(
                    self.levels
                        .iter_mut()
                        .map(|allergen_level| {
                            allergen_level
                                .update(message.clone(), config, clock)
                                .map(instance_message(allergen_level.allergen))
                        })
                        .collect(),
                )
            }
        }
    }
}
