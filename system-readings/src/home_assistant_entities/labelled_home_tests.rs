use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use super::{
    AreaPlacement, EntityIcon,
    entity_controls::{EntityControl, EntityPower, LevelKind, LevelPower, TriggerKind},
    entity_state_diffs::EntityStates,
    labelled_registry::LabelledRegistry,
};

fn decoded_records<Record: DeserializeOwned>(records: Value) -> Vec<Record> {
    serde_json::from_value(records).expect("fixture records decode")
}

fn living_room_registry() -> LabelledRegistry {
    LabelledRegistry::matching(
        "Sottomano",
        &decoded_records(json!([
            { "label_id": "sottomano", "name": "Sottomano" },
            { "label_id": "garden", "name": "Garden" },
        ])),
        &decoded_records(json!([
            { "area_id": "living_room", "name": "Living room" },
        ])),
        &decoded_records(json!([
            { "id": "lamp_device", "area_id": "living_room" },
        ])),
        decoded_records(json!([
            { "entity_id": "light.reading_lamp", "area_id": null, "device_id": "lamp_device",
              "labels": ["sottomano"], "disabled_by": null },
            { "entity_id": "scene.movie_night", "area_id": null, "device_id": null,
              "labels": ["sottomano"], "disabled_by": null },
            { "entity_id": "switch.pond_pump", "area_id": null, "device_id": null,
              "labels": ["garden"], "disabled_by": null },
            { "entity_id": "switch.old_heater", "area_id": "living_room", "device_id": null,
              "labels": ["sottomano"], "disabled_by": "user" },
        ])),
    )
    .expect("the label exists")
}

#[test]
fn label_keeps_only_enabled_tagged_entities_placed_by_device_area() {
    let registry = living_room_registry();
    assert_eq!(
        registry.labelled_entity_ids(),
        vec!["light.reading_lamp", "scene.movie_night"]
    );
    assert_eq!(
        registry.entity_placements.get("light.reading_lamp"),
        Some(&AreaPlacement::Named {
            area_name: "Living room".to_owned(),
            area_id: "living_room".to_owned(),
        })
    );
    assert_eq!(
        registry.entity_placements.get("scene.movie_night"),
        Some(&AreaPlacement::Unplaced)
    );
}

#[test]
fn unknown_label_is_refused() {
    let refused = LabelledRegistry::matching("missing", &[], &[], &[], Vec::new());
    assert!(refused.is_err());
}

#[test]
fn state_diffs_add_change_and_remove_entities() {
    let mut states = EntityStates::default();
    states
        .apply_event(json!({ "a": {
            "light.reading_lamp": { "s": "on", "a": {
                "friendly_name": "Reading lamp", "brightness": 255,
                "supported_color_modes": ["brightness"] } },
            "scene.movie_night": { "s": "unknown", "a": { "friendly_name": "Movie night" } },
        } }))
        .expect("additions decode");
    states
        .apply_event(json!({ "c": {
            "light.reading_lamp": { "+": { "s": "off" }, "-": { "a": ["brightness"] } },
        } }))
        .expect("changes decode");
    let home = living_room_registry().labelled_home(&states).unwrap();
    assert_eq!(home.areas.len(), 2);
    let lamp = &home.areas[0].entities[0];
    assert_eq!(lamp.friendly_name, "Reading lamp");
    assert!(matches!(
        lamp.control,
        EntityControl::Level {
            power: LevelPower::Toggles(EntityPower::Off),
            ..
        }
    ));
    assert_eq!(
        home.areas[1].entities[0].control,
        EntityControl::Trigger(TriggerKind::Scene)
    );
    states
        .apply_event(json!({ "r": ["scene.movie_night"] }))
        .expect("removals decode");
    assert_eq!(
        living_room_registry()
            .labelled_home(&states)
            .unwrap()
            .areas
            .len(),
        1
    );
}

fn reading_lamp_icon(states: &EntityStates) -> EntityIcon {
    living_room_registry().labelled_home(states).unwrap().areas[0].entities[0]
        .icon
        .clone()
}

#[test]
fn icon_follows_attribute_additions_changes_and_removals() {
    let mut states = EntityStates::default();
    states
        .apply_event(json!({ "a": { "light.reading_lamp": { "s": "on", "a": {
            "supported_color_modes": ["onoff"] } } } }))
        .expect("additions decode");
    assert_eq!(reading_lamp_icon(&states), EntityIcon::DomainDefault);
    states
        .apply_event(json!({ "c": { "light.reading_lamp": {
            "+": { "a": { "icon": "mdi:desk-lamp" } } } } }))
        .expect("icon additions decode");
    assert_eq!(
        reading_lamp_icon(&states),
        EntityIcon::Named("mdi:desk-lamp".to_owned())
    );
    states
        .apply_event(json!({ "c": { "light.reading_lamp": {
            "+": { "a": { "icon": "mdi:bookshelf" } } } } }))
        .expect("icon changes decode");
    assert_eq!(
        reading_lamp_icon(&states),
        EntityIcon::Named("mdi:bookshelf".to_owned())
    );
    states
        .apply_event(json!({ "c": { "light.reading_lamp": { "-": { "a": ["icon"] } } } }))
        .expect("icon removals decode");
    assert_eq!(reading_lamp_icon(&states), EntityIcon::DomainDefault);
}

fn attribute_map(attributes: Value) -> Map<String, Value> {
    serde_json::from_value(attributes).expect("fixture attributes decode")
}

#[test]
fn climate_target_becomes_bounded_slider() {
    let control = EntityControl::decoded(
        "climate.hallway",
        "heat",
        &attribute_map(json!({
            "temperature": 20.5, "min_temp": 7, "max_temp": 30, "target_temp_step": 0.5,
        })),
    )
    .unwrap();
    let EntityControl::Level { setting, power } = control else {
        panic!("climate with a target decodes to a level");
    };
    assert_eq!(setting.kind, LevelKind::TargetTemperature);
    assert!((setting.value - 20.5).abs() < f32::EPSILON);
    assert_eq!(power, LevelPower::Fixed);
}

#[test]
fn onoff_light_and_unknown_domains_stay_simple() {
    assert_eq!(
        EntityControl::decoded(
            "light.porch",
            "on",
            &attribute_map(json!({ "supported_color_modes": ["onoff"] })),
        )
        .unwrap(),
        EntityControl::Switch(EntityPower::On)
    );
    assert!(matches!(
        EntityControl::decoded(
            "sensor.outdoor_temperature",
            "12.4",
            &attribute_map(json!({ "unit_of_measurement": "°C" })),
        )
        .unwrap(),
        EntityControl::Reading(_)
    ));
    assert_eq!(
        EntityControl::decoded("switch.kettle", "unavailable", &Map::new()).unwrap(),
        EntityControl::Unavailable
    );
}
