use std::io;

use pipewire::spa::{
    pod::{
        Object, Pod, Property, PropertyFlags, Value, ValueArray, deserialize::PodDeserializer,
        serialize::PodSerializer,
    },
    sys::{
        SPA_PARAM_AVAILABILITY_no, SPA_PARAM_Props, SPA_PARAM_ROUTE_available,
        SPA_PARAM_ROUTE_device, SPA_PARAM_ROUTE_devices, SPA_PARAM_ROUTE_index,
        SPA_PARAM_ROUTE_info, SPA_PARAM_ROUTE_props, SPA_PARAM_ROUTE_save, SPA_PARAM_Route,
        SPA_PROP_channelVolumes, SPA_PROP_mute, SPA_TYPE_OBJECT_ParamRoute, SPA_TYPE_OBJECT_Props,
    },
    utils::Id,
};

use super::{
    MuteState, OutputKind,
    audio_graph::{EnumeratedRoute, KindHint, LevelsUpdate, PortAvailability, RouteLevels},
    level_resolution::LevelChange,
};

pub(crate) fn parse_props(pod: &Pod) -> Option<LevelsUpdate> {
    parse_object(pod, SPA_TYPE_OBJECT_Props)
        .as_ref()
        .map(levels_update)
}

pub(crate) fn parse_route(pod: &Pod) -> Option<RouteLevels> {
    let object = parse_object(pod, SPA_TYPE_OBJECT_ParamRoute)?;
    Some(RouteLevels {
        index: route_number(&object, SPA_PARAM_ROUTE_index, "index")?,
        route_device: route_number(&object, SPA_PARAM_ROUTE_device, "device")?,
        port_kind: route_info_value(&object, "port.type")
            .and_then(OutputKind::port_type_kind)
            .map_or(KindHint::Unhinted, KindHint::Hinted),
        update: nested_props(&object)
            .as_ref()
            .map(levels_update)
            .unwrap_or_default(),
    })
}

pub(crate) fn parse_enumerated_route(pod: &Pod) -> Option<EnumeratedRoute> {
    let object = parse_object(pod, SPA_TYPE_OBJECT_ParamRoute)?;
    let Value::ValueArray(ValueArray::Int(served_devices)) =
        property_value(&object, SPA_PARAM_ROUTE_devices)?
    else {
        return None;
    };
    Some(EnumeratedRoute {
        index: route_number(&object, SPA_PARAM_ROUTE_index, "index")?,
        route_devices: served_devices
            .iter()
            .filter_map(|served_device| {
                u32::try_from(*served_device)
                    .inspect_err(|_| {
                        tracing::warn!(%served_device, "audio: route serves a negative device");
                    })
                    .ok()
            })
            .collect(),
        availability: route_availability(&object),
    })
}

fn route_availability(object: &Object) -> PortAvailability {
    match property_value(object, SPA_PARAM_ROUTE_available) {
        Some(Value::Id(Id(availability))) if *availability == SPA_PARAM_AVAILABILITY_no => {
            PortAvailability::Unplugged
        }
        _ => PortAvailability::Available,
    }
}

fn route_number(object: &Object, key: u32, field_name: &str) -> Option<u32> {
    let signed_number = pod_integer_property(object, key)?;
    u32::try_from(signed_number)
        .inspect_err(|_| {
            tracing::warn!(%field_name, %signed_number, "audio: route is negative");
        })
        .ok()
}

fn route_info_value<'object>(object: &'object Object, key: &str) -> Option<&'object str> {
    let Value::Struct(fields) = property_value(object, SPA_PARAM_ROUTE_info)? else {
        return None;
    };
    fields
        .get(1..)?
        .as_chunks::<2>()
        .0
        .iter()
        .find_map(|pair| match pair {
            [Value::String(name), Value::String(value)] if name == key => Some(value.as_str()),
            _ => None,
        })
}

fn parse_object(pod: &Pod, type_: u32) -> Option<Object> {
    let (_, value) = PodDeserializer::deserialize_any_from(pod.as_bytes())
        .inspect_err(|deserialize_failure| {
            tracing::warn!(error = ?deserialize_failure, "audio: cannot deserialize pipewire pod");
        })
        .ok()?;
    match value {
        Value::Object(object) if object.type_ == type_ => Some(object),
        _ => None,
    }
}

fn levels_update(object: &Object) -> LevelsUpdate {
    let mut changes = Vec::new();
    if let Some(channel_volumes) = pod_channel_volumes(object) {
        changes.push(LevelChange::Volumes(channel_volumes));
    }
    if let Some(mute_state) = pod_mute_state(object) {
        changes.push(LevelChange::Mute(mute_state));
    }
    LevelsUpdate { changes }
}

fn nested_props(object: &Object) -> Option<Object> {
    property_value(object, SPA_PARAM_ROUTE_props).and_then(|value| match value {
        Value::Object(nested) => Some(nested.clone()),
        _ => None,
    })
}

fn pod_channel_volumes(object: &Object) -> Option<Vec<f32>> {
    match property_value(object, SPA_PROP_channelVolumes)? {
        Value::ValueArray(ValueArray::Float(values)) => Some(values.clone()),
        _ => None,
    }
}

fn pod_mute_state(object: &Object) -> Option<MuteState> {
    match property_value(object, SPA_PROP_mute)? {
        Value::Bool(true) => Some(MuteState::Muted),
        Value::Bool(false) => Some(MuteState::Audible),
        _ => None,
    }
}

fn pod_integer_property(object: &Object, key: u32) -> Option<i32> {
    match property_value(object, key)? {
        Value::Int(value) => Some(*value),
        _ => None,
    }
}

fn property_value(object: &Object, key: u32) -> Option<&Value> {
    object
        .properties
        .iter()
        .find(|property| property.key == key)
        .map(|property| &property.value)
}

pub(crate) fn level_property(change: &LevelChange) -> Property {
    let (key, value) = match change {
        LevelChange::Volumes(volumes) => (
            SPA_PROP_channelVolumes,
            Value::ValueArray(ValueArray::Float(volumes.clone())),
        ),
        LevelChange::Mute(mute_state) => {
            (SPA_PROP_mute, Value::Bool(*mute_state == MuteState::Muted))
        }
    };
    Property {
        key,
        flags: PropertyFlags::empty(),
        value,
    }
}

pub(crate) fn props_object(properties: Vec<Property>) -> Value {
    Value::Object(Object {
        type_: SPA_TYPE_OBJECT_Props,
        id: SPA_PARAM_Props,
        properties,
    })
}

#[allow(clippy::cast_possible_wrap)]
pub(crate) fn route_object(index: u32, route_device: u32, change: &LevelChange) -> Value {
    let field = |key, value| Property {
        key,
        flags: PropertyFlags::empty(),
        value,
    };
    Value::Object(Object {
        type_: SPA_TYPE_OBJECT_ParamRoute,
        id: SPA_PARAM_Route,
        properties: vec![
            field(SPA_PARAM_ROUTE_index, Value::Int(index as i32)),
            field(SPA_PARAM_ROUTE_device, Value::Int(route_device as i32)),
            field(
                SPA_PARAM_ROUTE_props,
                props_object(vec![level_property(change)]),
            ),
            field(SPA_PARAM_ROUTE_save, Value::Bool(true)),
        ],
    })
}

pub(crate) fn pod_bytes(value: &Value) -> Option<Vec<u8>> {
    let (cursor, _) = PodSerializer::serialize(io::Cursor::new(Vec::new()), value)
        .inspect_err(|serialize_failure| {
            tracing::warn!(error = ?serialize_failure, "audio: cannot serialize pipewire pod");
        })
        .ok()?;
    Some(cursor.into_inner())
}
