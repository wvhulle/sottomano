use std::path::Path;

use sottomano_system_readings::{
    docker_container_engine::DOCKER_API_ROOT,
    podman_container_engine::libpod_running_containers::LIBPOD_API_ROOT,
    system_protocol_clients::http_json_client::{self, UnixSocketJsonClient},
};

use crate::sink_write_errors::GuestPowerError;

const NOT_FOUND_STATUS: u16 = 404;
const STOP_GRACE_SECONDS: u32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerEngineApi {
    Libpod,
    Docker,
}

impl ContainerEngineApi {
    const fn api_root(self) -> &'static str {
        match self {
            ContainerEngineApi::Libpod => LIBPOD_API_ROOT,
            ContainerEngineApi::Docker => DOCKER_API_ROOT,
        }
    }

    const fn grace_parameter(self) -> &'static str {
        match self {
            ContainerEngineApi::Libpod => "timeout",
            ContainerEngineApi::Docker => "t",
        }
    }
}

pub async fn stop_container(
    engine_api: ContainerEngineApi,
    engine_socket: &Path,
    container_id: &str,
) -> Result<(), GuestPowerError> {
    let stop_url = format!(
        "{}/containers/{container_id}/stop?{}={STOP_GRACE_SECONDS}",
        engine_api.api_root(),
        engine_api.grace_parameter()
    );
    match UnixSocketJsonClient::new(engine_socket)
        .post(&stop_url)
        .await
    {
        Ok(_)
        | Err(http_json_client::Error::Status {
            status: NOT_FOUND_STATUS,
            ..
        }) => Ok(()),
        Err(source) => Err(GuestPowerError::Http {
            target: format!("container {container_id}"),
            source,
        }),
    }
}

pub async fn start_container(
    engine_api: ContainerEngineApi,
    engine_socket: &Path,
    container_id: &str,
) -> Result<(), GuestPowerError> {
    let start_url = format!("{}/containers/{container_id}/start", engine_api.api_root());
    UnixSocketJsonClient::new(engine_socket)
        .post(&start_url)
        .await
        .map(drop)
        .map_err(|source| GuestPowerError::Http {
            target: format!("container {container_id}"),
            source,
        })
}
