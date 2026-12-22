use serde::Serialize;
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

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum ServiceData {
    NoData {},
    Brightness { brightness_pct: f32 },
    FanPercentage { percentage: f32 },
    CoverPosition { position: f32 },
    Temperature { temperature: f32 },
    Volume { volume_level: f32 },
    NumberValue { value: f32 },
}

#[derive(Debug, Serialize)]
struct ServiceCallBody<'entity> {
    entity_id: &'entity str,
    #[serde(flatten)]
    data: ServiceData,
}

struct ServiceRequest<'entity> {
    domain: &'entity str,
    service: &'static str,
    data: ServiceData,
}

fn service_request(entity_id: &str, service_call: EntityServiceCall) -> ServiceRequest<'_> {
    match service_call {
        EntityServiceCall::Toggle => ServiceRequest {
            domain: "homeassistant",
            service: "toggle",
            data: ServiceData::NoData {},
        },
        EntityServiceCall::Trigger(TriggerKind::Scene) => ServiceRequest {
            domain: "scene",
            service: "turn_on",
            data: ServiceData::NoData {},
        },
        EntityServiceCall::Trigger(TriggerKind::Script) => ServiceRequest {
            domain: "script",
            service: "turn_on",
            data: ServiceData::NoData {},
        },
        EntityServiceCall::Trigger(TriggerKind::Button) => ServiceRequest {
            domain: entity_domain(entity_id),
            service: "press",
            data: ServiceData::NoData {},
        },
        EntityServiceCall::SetLevel { kind, value } => match kind {
            LevelKind::LightBrightness => ServiceRequest {
                domain: "light",
                service: "turn_on",
                data: ServiceData::Brightness {
                    brightness_pct: value.round(),
                },
            },
            LevelKind::FanSpeed => ServiceRequest {
                domain: "fan",
                service: "set_percentage",
                data: ServiceData::FanPercentage {
                    percentage: value.round(),
                },
            },
            LevelKind::CoverPosition => ServiceRequest {
                domain: "cover",
                service: "set_cover_position",
                data: ServiceData::CoverPosition {
                    position: value.round(),
                },
            },
            LevelKind::TargetTemperature => ServiceRequest {
                domain: "climate",
                service: "set_temperature",
                data: ServiceData::Temperature { temperature: value },
            },
            LevelKind::MediaVolume => ServiceRequest {
                domain: "media_player",
                service: "volume_set",
                data: ServiceData::Volume {
                    volume_level: value / 100.0,
                },
            },
            LevelKind::NumberValue => ServiceRequest {
                domain: entity_domain(entity_id),
                service: "set_value",
                data: ServiceData::NumberValue { value },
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
        data,
    } = service_request(&entity_id, service_call);
    let service_url = format!(
        "{}/api/services/{domain}/{service}",
        login.server_url.trim_end_matches('/')
    );
    let authorization = format!("Bearer {access_token}");
    let response = HttpJsonClient::default()
        .post_json(
            &service_url,
            &[("Authorization", authorization.as_str())],
            &ServiceCallBody {
                entity_id: &entity_id,
                data,
            },
        )
        .await?;
    if response.status >= 400 {
        return Err(Error::status(response.status, response.body).into());
    }
    Ok(())
}
