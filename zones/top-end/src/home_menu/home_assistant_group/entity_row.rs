use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{Display, Formatter, Result as FmtResult},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::{Alignment, Element, Task, widget::row};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, NodeAction, NodeGestures, PressStates, SectionNode,
        panel_node::PanelNode,
    },
    slider_control::{ControlMessage, SliderAction, SliderShownIndicator},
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
    entity_controls::{EntityControl, LevelPower, ReadingUnit},
};
use sottomano_toml_config::Config;

use super::{
    area_group::{AreaGroup, AreaInput},
    entity_glyphs::entity_glyph,
    entity_level_slider::{EntitySlider, adopt_percent_scroll_step},
};

const ENTITY_SECTION_TITLE: &str = "Entity";

pub struct EntityRow {
    pub state: ChildState,
    pub entity: HomeEntity,
    pub slider: EntitySlider,
    pub sections: BTreeMap<EntitySection, SectionNode<EntityRow>>,
    pub press_states: PressStates<EntityRow, EntityPress>,
}

impl EntityRow {
    pub(crate) fn listed_sections() -> BTreeMap<EntitySection, SectionNode<EntityRow>> {
        BTreeMap::from([(
            EntitySection::Entity,
            SectionNode::<EntityRow>::listed(
                ENTITY_SECTION_TITLE,
                |node, input, _config, _clock| {
                    input.home.section(|_labelled_home| node.entity_body())
                },
            ),
        )])
    }

    pub(crate) fn listed_presses() -> PressStates<EntityRow, EntityPress> {
        PressStates {
            current: offered_press,
            presses: entity_presses(),
        }
    }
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

use super::entity_presses::{EntityPress, entity_presses, offered_press};

impl From<HomeEntity> for EntityRow {
    fn from(entity: HomeEntity) -> Self {
        Self {
            state: ChildState::default(),
            slider: EntitySlider::built(
                &entity.friendly_name,
                entity_glyph(&entity),
                &entity.control,
            ),
            entity,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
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
                    SliderAction::WriteLevel(value) => Some(EntityServiceCall::SetLevel {
                        kind: setting.kind,
                        value,
                    }),
                    SliderAction::SecondaryPressed => {
                        slider.expanding_slider.synced_value.abandon_request();
                        Some(EntityServiceCall::Toggle)
                    }
                    SliderAction::Opened | SliderAction::None => None,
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

impl Index<EntitySection> for EntityRow {
    type Output = SectionNode<EntityRow>;

    fn index(&self, section: EntitySection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for EntityRow {
    type ChildKey = EntitySection;
    type Child = SectionNode<EntityRow>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = AreaInput<'parent>;
    type Message = EntityRowMessage;

    fn child_keys(&self) -> impl Iterator<Item = EntitySection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<AreaGroup> for EntityRow {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        entity_glyph(&self.entity).into()
    }

    fn icon<'node>(
        &'node self,
        _input: AreaInput<'node>,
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
                self.icon(input, config, clock),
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

    fn gestures<'node>(
        &'node self,
        input: AreaInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, EntityRowMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
