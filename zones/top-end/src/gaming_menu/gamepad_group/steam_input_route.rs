use gamepad_steer_proxy::connected_gamepads::{GamepadTransport, InputRoute, PhysicalGamepadLink};
use sottomano_surfaces::hover_cards::{hover_card_body::Section, value_cells::LabeledValue};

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

pub fn steam_input_note(link: &PhysicalGamepadLink) -> Option<Section> {
    matches!(link.input_route, InputRoute::SteamInput(_)).then(|| {
        Section::note(
            "Held by Steam",
            "Steam has the controller open, so the kernel driver steps back. Buttons arrive \
             through the virtual pad Steam creates, and the battery level is read from the \
             reports the dongle sends to Steam, every 30 seconds.",
        )
    })
}
