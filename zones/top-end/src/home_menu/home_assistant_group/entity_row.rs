use std::{borrow::Cow, rc::Rc};

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Task, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    slider_control::{Action, ControlMessage, SliderShownIndicator},
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        MouseGesture,
        hover_card_body::{
            Section, SectionBadge, SectionBody, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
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

use super::entity_level_slider::{EntitySlider, level_glyph};

pub struct EntityRow {
    pub entity: HomeEntity,
    pub slider: EntitySlider,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum EntityRowMessage {
    Pressed,
    Control(ControlMessage),
    Call(EntityServiceCall),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for EntityRowMessage {
    fn from(message: NodeStateMessage) -> Self {
        EntityRowMessage::State(message)
    }
}

fn entity_glyph(entity: &HomeEntity) -> Phosphor {
    match &entity.control {
        EntityControl::Level { setting, .. } => level_glyph(setting.kind),
        EntityControl::Trigger(TriggerKind::Scene) => Phosphor::MagicWand(Weight::Regular),
        EntityControl::Trigger(TriggerKind::Script) => Phosphor::Play(Weight::Regular),
        EntityControl::Trigger(TriggerKind::Button) => Phosphor::HandTap(Weight::Regular),
        EntityControl::Unavailable => Phosphor::WarningCircle(Weight::Regular),
        EntityControl::Switch(_) | EntityControl::Reading(_) => {
            match entity_domain(&entity.entity_id) {
                "light" => Phosphor::Lightbulb(Weight::Regular),
                "fan" => Phosphor::Fan(Weight::Regular),
                "cover" => Phosphor::Door(Weight::Regular),
                "media_player" => Phosphor::SpeakerHigh(Weight::Regular),
                "climate" => Phosphor::Thermometer(Weight::Regular),
                "automation" => Phosphor::Robot(Weight::Regular),
                "switch" | "input_boolean" | "siren" => Phosphor::Plug(Weight::Regular),
                _ => Phosphor::Gauge(Weight::Regular),
            }
        }
    }
}

fn press_does(entity: &HomeEntity, power: EntityPower) -> &'static str {
    match (entity_domain(&entity.entity_id), power) {
        ("cover", EntityPower::On) => "close",
        ("cover", EntityPower::Off) => "open",
        ("automation", EntityPower::On) => "disable the automation",
        ("automation", EntityPower::Off) => "enable the automation",
        (_, EntityPower::On) => "turn off",
        (_, EntityPower::Off) => "turn on",
    }
}

fn trigger_does(trigger: TriggerKind) -> &'static str {
    match trigger {
        TriggerKind::Scene => "activate the scene",
        TriggerKind::Script => "run the script",
        TriggerKind::Button => "press the button",
    }
}

impl EntityRow {
    #[must_use]
    pub fn created(entity: HomeEntity, state: IndicatorState) -> Self {
        Self {
            slider: EntitySlider::built(&entity.friendly_name, &entity.control),
            entity,
            state,
        }
    }

    #[must_use]
    pub fn adopt(self, entity: HomeEntity) -> Self {
        Self {
            slider: self.slider.followed(
                &entity.friendly_name,
                &self.entity.control,
                &entity.control,
            ),
            entity,
            state: self.state,
        }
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

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, EntityRowMessage> {
        status_glyph(
            IconGlyph::from(entity_glyph(&self.entity)),
            self.look(),
            config.theme.font.icon_size_px,
        )
    }

    fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, EntityRowMessage> {
        match (&self.slider, &self.entity.control) {
            (EntitySlider::Level(slider), _) => {
                slider.menu_view(config).map(EntityRowMessage::Control)
            }
            (EntitySlider::Levelless, EntityControl::Trigger(_)) => Space::new().into(),
            (EntitySlider::Levelless, _) => {
                panel_text(&config.theme.font, self.value_text()).into()
            }
        }
    }

    fn panel_view<'node>(&'node self, config: &'node Config) -> Element<'node, EntityRowMessage> {
        match &self.slider {
            EntitySlider::Level(slider) => slider
                .view(
                    config,
                    SliderShownIndicator {
                        face: slider.indicator_face(),
                        readout: slider.indicator_readout(config.calendar.locale),
                    },
                )
                .map(EntityRowMessage::Control),
            EntitySlider::Levelless => self.icon_view(config),
        }
    }
}

impl PanelNode for EntityRow {
    type Message = EntityRowMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, EntityRowMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, ())
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.entity.friendly_name.clone())
                        .icon(glyph_looks(
                            IconGlyph::from(entity_glyph(&self.entity)),
                            self.look(),
                            config.theme.font.icon_size_px,
                        ))
                        .value(self.value_view(config))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => match &self.slider {
                EntitySlider::Level(_) => {
                    PanelItem::new(self.panel_view(config)).view(&self.state, parent_state, config)
                }
                EntitySlider::Levelless => PanelItem::new(self.icon_view(config))
                    .value(panel_text(&config.theme.font, self.value_text()).into())
                    .pressed_by(self.gestures(config, ()))
                    .view(&self.state, parent_state, config),
            },
            DrawPlacement::Handle(_) => self.panel_view(config),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, EntityRowMessage> {
        let press = |does: &'static str, response| NodeGesture {
            gesture: MouseGesture::LeftClick,
            does: Cow::Borrowed(does),
            response,
        };
        let gestures = match &self.entity.control {
            EntityControl::Switch(power) => vec![press(
                press_does(&self.entity, *power),
                GestureResponse::Switches {
                    position: SwitchPosition::from(*power),
                    message: EntityRowMessage::Pressed,
                },
            )],
            EntityControl::Trigger(trigger) => vec![press(
                trigger_does(*trigger),
                GestureResponse::Sends(EntityRowMessage::Pressed),
            )],
            EntityControl::Level { .. } => vec![NodeGesture {
                gesture: MouseGesture::Scroll,
                does: Cow::Borrowed("change the level"),
                response: GestureResponse::Scrolls(Rc::new(|delta| {
                    EntityRowMessage::Control(ControlMessage::Scroll(delta))
                })),
            }],
            EntityControl::Reading(_) | EntityControl::Unavailable => Vec::new(),
        };
        NodeGestures { gestures }
    }

    fn update(
        &mut self,
        message: EntityRowMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<EntityRowMessage> {
        let requested_call = match message {
            EntityRowMessage::State(message) => return self.state.update(message, parent_state),
            EntityRowMessage::Call(_) => return NodeAction::None,
            EntityRowMessage::Pressed => match &self.entity.control {
                EntityControl::Switch(_) => EntityServiceCall::Toggle,
                EntityControl::Trigger(trigger) => EntityServiceCall::Trigger(*trigger),
                EntityControl::Level { .. }
                | EntityControl::Reading(_)
                | EntityControl::Unavailable => return NodeAction::None,
            },
            EntityRowMessage::Control(control_message) => {
                let EntitySlider::Level(slider) = &mut self.slider else {
                    return NodeAction::None;
                };
                match slider.update(control_message) {
                    Action::Commit(value) => {
                        let EntityControl::Level { setting, .. } = &self.entity.control else {
                            return NodeAction::None;
                        };
                        EntityServiceCall::SetLevel {
                            kind: setting.kind,
                            value,
                        }
                    }
                    Action::Right => EntityServiceCall::Toggle,
                    Action::Adjust(_) | Action::Opened | Action::None => return NodeAction::None,
                }
            }
        };
        NodeAction::Run(Task::done(EntityRowMessage::Call(requested_call)))
    }
}

impl CardedNode for EntityRow {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.entity.entity_id.clone()))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let level_entry = match &self.slider {
            EntitySlider::Level(slider) => vec![LabeledValue::new("Level", slider.readout_cell())],
            EntitySlider::Levelless => Vec::new(),
        };
        self.gestures(config, from_parent).hover_card([Section {
            title: "Entity",
            badge: SectionBadge::ShellBuilt,
            body: SectionBody::from(dictionary_table(
                [
                    LabeledValue::new("Name", self.entity.friendly_name.as_str()),
                    LabeledValue::new("State", self.entity.state_text.as_str()),
                ]
                .into_iter()
                .chain(level_entry)
                .chain([LabeledValue::new("Entity", self.entity.entity_id.as_str())]),
            )),
        }])
    }
}
