use std::{collections::BTreeMap, rc::Rc};

use corredo::press_actions::MouseGesture;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        GestureResponse,
        press_states::{PressNode, PressOffer, PressResponse},
    },
    slider_control::ControlMessage,
    toggle_control::SwitchPosition,
};
use sottomano_system_readings::home_assistant_entities::entity_controls::{
    EntityControl, EntityPower, TriggerKind, entity_domain,
};

use super::{
    area_group::AreaInput,
    entity_row::{EntityRow, EntityRowMessage},
};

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

pub(super) fn offered_press(
    entity_row: &EntityRow,
    _input: AreaInput<'_>,
) -> PressOffer<EntityPress> {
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

pub(super) fn entity_press(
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

pub(super) fn entity_presses() -> BTreeMap<EntityPress, Vec<PressNode<EntityRow, EntityPress>>> {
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
