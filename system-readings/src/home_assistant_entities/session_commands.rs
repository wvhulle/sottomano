use serde::Serialize;

use super::websocket_session::CommandId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum RegistryChange {
    #[serde(rename = "entity_registry_updated")]
    Entity,
    #[serde(rename = "device_registry_updated")]
    Device,
    #[serde(rename = "area_registry_updated")]
    Area,
    #[serde(rename = "label_registry_updated")]
    Label,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type")]
pub enum SessionCommand {
    #[serde(rename = "config/label_registry/list")]
    LabelRegistryList,
    #[serde(rename = "config/area_registry/list")]
    AreaRegistryList,
    #[serde(rename = "config/device_registry/list")]
    DeviceRegistryList,
    #[serde(rename = "config/entity_registry/list")]
    EntityRegistryList,
    #[serde(rename = "subscribe_events")]
    SubscribeEvents { event_type: RegistryChange },
    #[serde(rename = "subscribe_entities")]
    SubscribeEntities { entity_ids: Vec<String> },
    #[serde(rename = "unsubscribe_events")]
    UnsubscribeEvents { subscription: CommandId },
}

#[derive(Debug, Serialize)]
pub struct NumberedCommand {
    pub id: CommandId,
    #[serde(flatten)]
    pub command: SessionCommand,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename = "auth")]
pub struct AuthMessage<'token> {
    pub access_token: &'token str,
}
