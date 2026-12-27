use std::{
    collections::BTreeMap,
    fmt::{Display, Formatter, Result as FmtResult},
    rc::Rc,
};

use corredo::{popovers::ControlledValue, press_actions::MouseGesture};
use iced::{Alignment, Element, Task, widget::row};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildEvent, ChildState, GestureResponse, IndexedIndicator, IndicatorNode, IndicatorState,
        NodeAction, PressStates, SectionNode,
        press_states::{PressNode, PressOffer, PressResponse},
    },
    slider_control::{Action, ControlMessage, SliderShownIndicator},
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_commands::home_assistant_services::EntityServiceCall;
use sottomano_system_readings::home_assistant_entities::{
    HomeEntity,
    entity_controls::{
        EntityControl, EntityPower, LevelPower, ReadingUnit, TriggerKind, entity_domain,
    },
};
use sottomano_toml_config::Config;

use super::{
    area_group::{AreaGroup, AreaInput},
    entity_glyphs::entity_glyph,
    entity_level_slider::{EntitySlider, adopt_percent_scroll_step},
};

const ENTITY_SECTION_TITLE: &str = "Entity";

pub struct EntityRow {
    pub entity: HomeEntity,
    pub slider: EntitySlider,
}

#[derive(Debug, Clone)]
pub enum EntityRowMessage {
    Pressed,
    Control(ControlMessage),
    Call(EntityServiceCall),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntitySection {
    Entity,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntityPress {
    DeviceOff,
    DeviceOn,
    CoverClosed,
    CoverOpen,
    AutomationDisabled,
    AutomationEnabled,
    Scene,
    Script,
    Button,
    Level,
}

impl From<TriggerKind> for EntityPress {
    fn from(trigger: TriggerKind) -> Self {
        match trigger {
            TriggerKind::Scene => EntityPress::Scene,
            TriggerKind::Script => EntityPress::Script,
            TriggerKind::Button => EntityPress::Button,
        }
    }
}

fn offered_press(entity_row: &EntityRow, _input: AreaInput<'_>) -> PressOffer<EntityPress> {
    let entity = &entity_row.entity;
    match &entity.control {
        EntityControl::Switch(power) => {
            PressOffer::Offered(match (entity_domain(&entity.entity_id), power) {
                ("cover", EntityPower::On) => EntityPress::CoverOpen,
                ("cover", EntityPower::Off) => EntityPress::CoverClosed,
                ("automation", EntityPower::On) => EntityPress::AutomationEnabled,
                ("automation", EntityPower::Off) => EntityPress::AutomationDisabled,
                (_, EntityPower::On) => EntityPress::DeviceOn,
                (_, EntityPower::Off) => EntityPress::DeviceOff,
            })
        }
        EntityControl::Trigger(trigger) => PressOffer::Offered((*trigger).into()),
        EntityControl::Level { .. } => PressOffer::Offered(EntityPress::Level),
        EntityControl::Reading(_) | EntityControl::Unavailable => PressOffer::Unoffered,
    }
}

fn entity_press(
    gesture: MouseGesture,
    does: &'static str,
    respond: PressResponse<EntityRow, EntityPress>,
) -> Vec<PressNode<EntityRow, EntityPress>> {
    vec![PressNode {
        gesture,
        does,
        respond,
    }]
}

fn entity_presses() -> BTreeMap<EntityPress, Vec<PressNode<EntityRow, EntityPress>>> {
    let turns_on = |does| {
        entity_press(
            MouseGesture::LeftClick,
            does,
            |_node, _press, _input, _config| GestureResponse::Switches {
                position: SwitchPosition::Off,
                message: EntityRowMessage::Pressed,
            },
        )
    };
    let turns_off = |does| {
        entity_press(
            MouseGesture::LeftClick,
            does,
            |_node, _press, _input, _config| GestureResponse::Switches {
                position: SwitchPosition::On,
                message: EntityRowMessage::Pressed,
            },
        )
    };
    let triggers = |does| {
        entity_press(
            MouseGesture::LeftClick,
            does,
            |_node, _press, _input, _config| GestureResponse::Sends(EntityRowMessage::Pressed),
        )
    };
    BTreeMap::from([
        (EntityPress::DeviceOff, turns_on("turn on")),
        (EntityPress::DeviceOn, turns_off("turn off")),
        (EntityPress::CoverClosed, turns_on("open")),
        (EntityPress::CoverOpen, turns_off("close")),
        (
            EntityPress::AutomationDisabled,
            turns_on("enable the automation"),
        ),
        (
            EntityPress::AutomationEnabled,
            turns_off("disable the automation"),
        ),
        (EntityPress::Scene, triggers("activate the scene")),
        (EntityPress::Script, triggers("run the script")),
        (EntityPress::Button, triggers("press the button")),
        (
            EntityPress::Level,
            entity_press(
                MouseGesture::Scroll,
                "change the level",
                |_node, _press, _input, _config| {
                    GestureResponse::Scrolls(Rc::new(|delta| {
                        EntityRowMessage::Control(ControlMessage::Scroll(delta))
                    }))
                },
            ),
        ),
    ])
}

pub fn entity_indicator(
    entity: HomeEntity,
) -> IndexedIndicator<EntityRow, EntitySection, EntityPress> {
    IndexedIndicator {
        node: EntityRow {
            slider: EntitySlider::built(
                &entity.friendly_name,
                entity_glyph(&entity),
                &entity.control,
            ),
            entity,
        },
        sections: BTreeMap::from([(
            EntitySection::Entity,
            SectionNode::<EntityRow>::listed(
                ENTITY_SECTION_TITLE,
                |node, input, _config, _clock| {
                    input.home.section(|_labelled_home| node.entity_body())
                },
            ),
        )]),
        press_states: PressStates {
            current: offered_press,
            presses: entity_presses(),
        },
    }
}

impl EntityRow {
    fn entity_body(&self) -> SectionBody {
        let level_entry = match &self.slider {
            EntitySlider::Level(slider) => vec![LabeledValue::new("Level", slider.readout_cell())],
            EntitySlider::Levelless => Vec::new(),
        };
        SectionBody::from(dictionary_table(
            [
                LabeledValue::new("Name", self.entity.friendly_name.as_str()),
                LabeledValue::new("State", self.entity.state_text.as_str()),
            ]
            .into_iter()
            .chain(level_entry)
            .chain([LabeledValue::new("Entity", self.entity.entity_id.as_str())]),
        ))
    }

    fn look(&self) -> StatusLook {
        match &self.entity.control {
            EntityControl::Switch(power)
            | EntityControl::Level {
                power: LevelPower::Toggles(power),
                ..
            } => SwitchPosition::from(*power).into(),
            EntityControl::Unavailable => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
            EntityControl::Level {
                power: LevelPower::Fixed,
                ..
            }
            | EntityControl::Trigger(_)
            | EntityControl::Reading(_) => StatusLook::default(),
        }
    }

    fn value_text(&self) -> String {
        match &self.entity.control {
            EntityControl::Reading(ReadingUnit::Measured(unit)) => {
                format!("{} {unit}", self.entity.state_text)
            }
            EntityControl::Reading(ReadingUnit::Unitless)
            | EntityControl::Switch(_)
            | EntityControl::Unavailable => self.entity.state_text.clone(),
            EntityControl::Level { .. } | EntityControl::Trigger(_) => String::new(),
        }
    }

    fn requested_call(
        &mut self,
        message: EntityRowMessage,
        config: &Config,
    ) -> Option<EntityServiceCall> {
        match message {
            EntityRowMessage::Call(_) => None,
            EntityRowMessage::Pressed => match &self.entity.control {
                EntityControl::Switch(_) => Some(EntityServiceCall::Toggle),
                EntityControl::Trigger(trigger) => Some(EntityServiceCall::Trigger(*trigger)),
                EntityControl::Level { .. }
                | EntityControl::Reading(_)
                | EntityControl::Unavailable => None,
            },
            EntityRowMessage::Control(control_message) => {
                let EntitySlider::Level(slider) = &mut self.slider else {
                    return None;
                };
                let EntityControl::Level { setting, .. } = &self.entity.control else {
                    return None;
                };
                adopt_percent_scroll_step(slider, setting.kind, config.sliders.scroll_step);
                match slider.update(control_message) {
                    Action::Commit(value) => Some(EntityServiceCall::SetLevel {
                        kind: setting.kind,
                        value,
                    }),
                    Action::Right => Some(EntityServiceCall::Toggle),
                    Action::Adjust(_) | Action::Opened | Action::None => None,
                }
            }
        }
    }
}

impl Display for EntityRow {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(&self.entity.friendly_name)
    }
}

impl IndicatorNode for EntityRow {
    type Group = AreaGroup;

    fn icon<'node>(
        &'node self,
        _input: AreaInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, EntityRowMessage> {
        status_glyph(
            IconGlyph::from(entity_glyph(&self.entity)),
            self.look(),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _input: AreaInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, EntityRowMessage> {
        match (&self.slider, &self.entity.control) {
            (EntitySlider::Level(slider), _) => ControlledValue::Uncontrolled(
                slider.menu_view(config).map(EntityRowMessage::Control),
            ),
            (EntitySlider::Levelless, EntityControl::Trigger(_)) => ControlledValue::Absent,
            (EntitySlider::Levelless, _) => ControlledValue::Uncontrolled(
                panel_text(&config.theme.font, self.value_text()).into(),
            ),
        }
    }

    fn pinned_view<'node>(
        &'node self,
        input: AreaInput<'node>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, EntityRowMessage> {
        match &self.slider {
            EntitySlider::Level(slider) => slider
                .view(
                    config,
                    SliderShownIndicator {
                        face: slider.indicator_face(config),
                        readout: slider.indicator_readout(config.calendar.locale),
                    },
                )
                .map(EntityRowMessage::Control),
            EntitySlider::Levelless => row![
                self.icon(input, state, config, clock),
                panel_text(&config.theme.font, self.value_text())
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: EntityRowMessage,
        _input: AreaInput<'_>,
        _state: &mut ChildState,
        config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<EntityRowMessage>> {
        match self.requested_call(message, config) {
            Some(service_call) => NodeAction::Run(Task::done(ChildEvent::Node(
                EntityRowMessage::Call(service_call),
            ))),
            None => NodeAction::None,
        }
    }

    fn reading_changed(
        &mut self,
        input: AreaInput<'_>,
        _state: &mut ChildState,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<EntityRowMessage>> {
        let Some(entity) = input.entity(&self.entity.entity_id) else {
            return NodeAction::None;
        };
        self.slider.follow(
            &entity.friendly_name,
            entity_glyph(entity),
            &self.entity.control,
            &entity.control,
        );
        self.entity = entity.clone();
        NodeAction::None
    }
}
