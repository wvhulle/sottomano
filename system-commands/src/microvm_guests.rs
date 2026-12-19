use std::path::Path;

use serde_json::json;
use sottomano_system_readings::{
    microvm_guests::hypervisor_command_lines::MicrovmHypervisor,
    system_protocol_clients::http_json_client::{RequestBody, UnixSocketJsonClient},
};

use crate::sink_write_errors::GuestPowerError;

const CLOUD_HYPERVISOR_POWER_BUTTON_URL: &str = "http://localhost/api/v1/vm.power-button";
const FIRECRACKER_ACTIONS_URL: &str = "http://localhost/actions";

pub async fn press_guest_power_button(
    hypervisor: MicrovmHypervisor,
    api_socket: &Path,
) -> Result<(), GuestPowerError> {
    let pressed = match hypervisor {
        MicrovmHypervisor::CloudHypervisor => {
            UnixSocketJsonClient::new(api_socket)
                .put(CLOUD_HYPERVISOR_POWER_BUTTON_URL, RequestBody::Empty)
                .await
        }
        MicrovmHypervisor::Firecracker => {
            UnixSocketJsonClient::new(api_socket)
                .put(
                    FIRECRACKER_ACTIONS_URL,
                    RequestBody::Json(&json!({"action_type": "SendCtrlAltDel"})),
                )
                .await
        }
        MicrovmHypervisor::Crosvm | MicrovmHypervisor::Kvmtool => {
            return Err(GuestPowerError::NoPowerButton(hypervisor.product_name()));
        }
    };
    pressed.map(|_| ()).map_err(|source| GuestPowerError::Http {
        target: api_socket.display().to_string(),
        source,
    })
}
