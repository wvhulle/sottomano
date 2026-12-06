use std::collections::HashMap;

use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
};
use sottomano_system_readings::screen_brightness_color::clightd_backlight::{
    Backlight, BacklightKind,
};

use super::{MonitorGroup, output_details::ConnectedOutput};
use crate::group_indicators::slider_control::SliderControl;

pub fn face(backlight: &Backlight) -> Phosphor {
    match backlight.kind {
        BacklightKind::Internal => Phosphor::Laptop(Weight::Regular),
        BacklightKind::External => Phosphor::Desktop(Weight::Regular),
    }
}

pub fn hover_card(
    backlight: &Backlight,
    brightness: ValueCell,
    output: Option<&ConnectedOutput>,
) -> Vec<Section> {
    let kind = match backlight.kind {
        BacklightKind::Internal => "Internal",
        BacklightKind::External => "External (DDC)",
    };
    let display_entries = [
        LabeledValue::new("Display", backlight.serial.as_str()),
        LabeledValue::new("Type", kind),
        LabeledValue::new("Brightness", brightness),
    ];
    let output_entries = output.into_iter().flat_map(ConnectedOutput::entries);
    vec![
        Section::new(
            "Display",
            dictionary_table(display_entries.into_iter().chain(output_entries)),
        ),
        Section::hardware_identity(output.iter().flat_map(|output| output.hardware_entries())),
    ]
}

impl MonitorGroup {
    pub(super) fn backlight_hover_card(
        &self,
        serial: &str,
        brightness_slider: &SliderControl,
        outputs: &HashMap<String, OutputInfo>,
    ) -> Vec<Section> {
        let Some(backlight) = self.backlights.get().and_then(|backlights| {
            backlights
                .iter()
                .find(|known_backlight| known_backlight.serial == serial)
        }) else {
            return Vec::new();
        };
        self.backlights.hover_card_with(hover_card(
            backlight,
            brightness_slider.readout_cell(),
            ConnectedOutput::driving(backlight, outputs).as_ref(),
        ))
    }
}
