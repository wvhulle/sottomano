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

struct ServiceRequest<'entity> {
    domain: &'entity str,
    service: &'static str,
    data: Value,
}

fn service_request(entity_id: &str, service_call: EntityServiceCall) -> ServiceRequest<'_> {
    match service_call {
        EntityServiceCall::Toggle => ServiceRequest {
            domain: "homeassistant",
            service: "toggle",
            data: json!({}),
        },
        EntityServiceCall::Trigger(TriggerKind::Scene) => ServiceRequest {
            domain: "scene",
            service: "turn_on",
            data: json!({}),
        },
        EntityServiceCall::Trigger(TriggerKind::Script) => ServiceRequest {
            domain: "script",
            service: "turn_on",
            data: json!({}),
        },
        EntityServiceCall::Trigger(TriggerKind::Button) => ServiceRequest {
            domain: entity_domain(entity_id),
            service: "press",
            data: json!({}),
        },
        EntityServiceCall::SetLevel { kind, value } => match kind {
            LevelKind::LightBrightness => ServiceRequest {
                domain: "light",
                service: "turn_on",
                data: json!({ "brightness_pct": value.round() }),
            },
            LevelKind::FanSpeed => ServiceRequest {
                domain: "fan",
                service: "set_percentage",
                data: json!({ "percentage": value.round() }),
            },
            LevelKind::CoverPosition => ServiceRequest {
                domain: "cover",
                service: "set_cover_position",
                data: json!({ "position": value.round() }),
            },
            LevelKind::TargetTemperature => ServiceRequest {
                domain: "climate",
                service: "set_temperature",
                data: json!({ "temperature": value }),
            },
            LevelKind::MediaVolume => ServiceRequest {
                domain: "media_player",
                service: "volume_set",
                data: json!({ "volume_level": value / 100.0 }),
            },
            LevelKind::NumberValue => ServiceRequest {
                domain: entity_domain(entity_id),
                service: "set_value",
                data: json!({ "value": value }),
            },
        },
    }
}

pub async fn call_entity_service(
    login: HomeAssistantLogin,
    entity_id: String,
    service_call: EntityServiceCall,
) -> Result<(), AuthenticatedFetchError> {
    let access_token = read_secret(&login.access_token)?;
    let ServiceRequest {
        domain,
        service,
        data: mut service_data,
    } = service_request(&entity_id, service_call);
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
