use sottomano_surfaces::hover_cards::{
    hover_card_body::{Caption, Section, SectionBadge, SectionBody, SectionContent},
    value_cells::LabeledValue,
};
use sottomano_system_readings::gamepad_controller_input::{
    evdev_gamepad_devices::{GamepadTransport, InputRoute, PhysicalGamepadLink},
    steam_input_facts::PairingEvidence,
};

const fn pairing_description(evidence: PairingEvidence) -> &'static str {
    match evidence {
        PairingEvidence::SteamControllerLog => "Steam's controller log",
        PairingEvidence::InputTimingCorrelation => "guessed from matching button timing",
        PairingEvidence::SoleRemainingCandidate => "guessed: the only unpaired dongle slot",
    }
}

pub fn connection_rows(link: &PhysicalGamepadLink) -> Vec<LabeledValue> {
    let mut rows = Vec::new();
    if link.transport == GamepadTransport::SteamDongle {
        rows.push(LabeledValue::new("Link", "Steam Puck dongle"));
    }
    if let InputRoute::SteamInput(facts) = link.input_route {
        rows.push(LabeledValue::new("Input", "Steam Input virtual pad"));
        rows.push(LabeledValue::new(
            "Paired by",
            pairing_description(facts.pairing),
        ));
    }
    rows
}

pub fn steam_input_note(link: &PhysicalGamepadLink) -> Option<Section> {
    matches!(link.input_route, InputRoute::SteamInput(_)).then(|| Section {
        title: "Held by Steam",
        badge: SectionBadge::ShellBuilt,
        body: SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph(
                "Steam has the controller open, so the kernel driver steps back. Buttons arrive \
                 through the virtual pad Steam creates, and the battery level is read from the \
                 reports the dongle sends to Steam, every 30 seconds."
                    .to_owned(),
            ),
        },
    })
}
