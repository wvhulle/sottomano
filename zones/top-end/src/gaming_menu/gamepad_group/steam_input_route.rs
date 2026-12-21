use gamepad_steer_proxy::connected_gamepads::{GamepadTransport, InputRoute, PhysicalGamepadLink};
use sottomano_surfaces::hover_cards::value_cells::LabeledValue;

pub fn connection_rows(link: &PhysicalGamepadLink) -> Vec<LabeledValue> {
    let mut rows = Vec::new();
    if link.transport == GamepadTransport::SteamDongle {
        rows.push(LabeledValue::new("Link", "Steam Puck dongle"));
    }
    if let InputRoute::SteamInput(facts) = link.input_route {
        rows.push(LabeledValue::new("Input", "Steam Input virtual pad"));
        rows.push(LabeledValue::new("Paired by", facts.pairing.description()));
    }
    rows
}
