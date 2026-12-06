use sottomano_surfaces::hover_cards::{
    hover_card_body::{Section, dictionary_table},
    value_cells::LabeledValue,
};

use super::ColorTemperatureGroup;
use crate::group_indicators::slider_control::SliderControl;

impl ColorTemperatureGroup {
    pub(super) fn warmth_sections(&self, warmth: &SliderControl) -> Vec<Section> {
        self.gamma.hover_card_with(vec![Section::new(
            "Setting",
            dictionary_table([LabeledValue::new("Temperature", warmth.readout_cell())]),
        )])
    }
}
