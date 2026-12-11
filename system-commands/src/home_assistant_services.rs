use serde_json::{Value, json};
use sottomano_system_readings::{
    home_assistant_entities::{
        HomeAssistantLogin,
        entity_controls::{LevelKind, TriggerKind, entity_domain},
    },
    secret_file_reads::{AuthenticatedFetchError, read_secret},
    system_protocol_clients::http_json_client::{Error, HttpJsonClient},
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EntityServiceCall {
    Toggle,
    Trigger(TriggerKind),
    SetLevel { kind: LevelKind, value: f32 },
}

fn service_request(
    entity_id: &str,
    service_call: EntityServiceCall,
) -> (&str, &'static str, Value) {
    match service_call {
        EntityServiceCall::Toggle => ("homeassistant", "toggle", json!({})),
        EntityServiceCall::Trigger(TriggerKind::Scene) => ("scene", "turn_on", json!({})),
        EntityServiceCall::Trigger(TriggerKind::Script) => ("script", "turn_on", json!({})),
        EntityServiceCall::Trigger(TriggerKind::Button) => {
            (entity_domain(entity_id), "press", json!({}))
        }
        EntityServiceCall::SetLevel { kind, value } => match kind {
            LevelKind::LightBrightness => (
                "light",
                "turn_on",
                json!({ "brightness_pct": value.round() }),
            ),
            LevelKind::FanSpeed => (
                "fan",
                "set_percentage",
                json!({ "percentage": value.round() }),
            ),
            LevelKind::CoverPosition => (
                "cover",
                "set_cover_position",
                json!({ "position": value.round() }),
            ),
            LevelKind::TargetTemperature => (
                "climate",
                "set_temperature",
                json!({ "temperature": value }),
            ),
            LevelKind::MediaVolume => (
                "media_player",
                "volume_set",
                json!({ "volume_level": value / 100.0 }),
            ),
            LevelKind::NumberValue => (
                entity_domain(entity_id),
                "set_value",
                json!({ "value": value }),
            ),
        },
    }
}

pub async fn call_entity_service(
    login: HomeAssistantLogin,
    entity_id: String,
    service_call: EntityServiceCall,
) -> Result<(), AuthenticatedFetchError> {
    let access_token = read_secret(&login.access_token)?;
    let (domain, service, mut service_data) = service_request(&entity_id, service_call);
    let service_url = format!(
        "{}/api/services/{domain}/{service}",
        login.server_url.trim_end_matches('/')
    );
    service_data["entity_id"] = Value::from(entity_id.as_str());
    let authorization = format!("Bearer {access_token}");
    let response = HttpJsonClient::default()
        .post_json(
            &service_url,
            &[("Authorization", authorization.as_str())],
            &service_data,
        )
        .await?;
    if response.status >= 400 {
        return Err(Error::status(response.status, response.body).into());
    }
    Ok(())
}
