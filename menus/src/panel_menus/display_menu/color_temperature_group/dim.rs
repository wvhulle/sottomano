use sottomano_surfaces::hover_cards::{
    hover_card_body::{Section, dictionary_table},
    value_cells::LabeledValue,
};

use super::ColorTemperatureGroup;
use crate::group_indicators::slider_control::SliderControl;

impl ColorTemperatureGroup {
    pub(super) fn dim_sections(&self, dim: &SliderControl) -> Vec<Section> {
        self.gamma.hover_card_with(vec![Section::new(
            "Setting",
            dictionary_table([LabeledValue::new("Dim", dim.readout_cell())]),
        )])
    }
}
