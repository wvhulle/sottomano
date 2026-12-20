use gamepad_steer_proxy::{
    connected_gamepads::distinguishing_name, player_indicators::ControllerMarking,
};
use sottomano_surfaces::hover_cards::{hover_card_body::Section, value_cells::LabeledValue};

pub trait ControllerMarkingLabels {
    fn identity_ordinal(self) -> Option<u8>;
    fn alias_label(self, model_name: &str) -> Option<String>;
    fn player_indicators(self) -> impl Iterator<Item = LabeledValue>;
    fn numbering_note(self) -> Option<Section>;
}

impl ControllerMarkingLabels for ControllerMarking<'_> {
    fn identity_ordinal(self) -> Option<u8> {
        match self {
            ControllerMarking::PlayerLights(lit_player) => Some(lit_player.number),
            ControllerMarking::PairedAlias(_) | ControllerMarking::IconOnly => None,
        }
    }

    fn alias_label(self, model_name: &str) -> Option<String> {
        match self {
            ControllerMarking::PairedAlias(alias) => Some(distinguishing_name(alias, model_name)),
            ControllerMarking::PlayerLights(_) | ControllerMarking::IconOnly => None,
        }
    }

    fn player_indicators(self) -> impl Iterator<Item = LabeledValue> {
        let lit_player = match self {
            ControllerMarking::PlayerLights(lit_player) => Some(lit_player),
            ControllerMarking::PairedAlias(_) | ControllerMarking::IconOnly => None,
        };
        lit_player.into_iter().flat_map(|lit_player| {
            [
                LabeledValue::new("Player", lit_player.number.to_string()),
                LabeledValue::new(
                    "Lights",
                    lit_player
                        .leds_lit
                        .iter()
                        .map(|lit| if *lit { '●' } else { '○' })
                        .collect::<String>(),
                ),
            ]
        })
    }

    fn numbering_note(self) -> Option<Section> {
        match self {
            ControllerMarking::PlayerLights(_) => Some(Section::note(
                "Player numbered by the kernel",
                "Assigned in the order the controllers connected, and shown on the controller's \
                 lights. Games may number players differently, for example by who presses a \
                 button first.",
            )),
            ControllerMarking::PairedAlias(_) | ControllerMarking::IconOnly => None,
        }
    }
}
