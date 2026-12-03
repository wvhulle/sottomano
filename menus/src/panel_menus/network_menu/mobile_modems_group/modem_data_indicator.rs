use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::network_connectivity::modem_manager_mobile::{
    BearerTraffic, Mobile,
};
use sottomano_toml_config::severity::Severity;

use super::MobileModemsGroup;
use crate::group_indicators::group_indicator::GroupIndicator;
pub struct ModemDataIndicator<'view> {
    pub modem: &'view Mobile,
}

impl<'view> ModemDataIndicator<'view> {
    pub fn indicator(self) -> GroupIndicator<'view> {
        GroupIndicator::glyph_only(
            "Mobile data",
            Phosphor::ArrowsDownUp(Weight::Regular).into(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        )
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub fn hover_card(&self) -> Vec<Section> {
        let BearerTraffic::Counted { received, sent } = self.modem.traffic else {
            return vec![Section::new("Transferred", dictionary_table(Vec::new()))];
        };
        vec![Section::new(
            "Transferred",
            dictionary_table([
                LabeledValue::new("Received (RX)", Quantity::size(received)),
                LabeledValue::new("Sent (TX)", Quantity::size(sent)),
            ]),
        )]
    }
}

impl MobileModemsGroup {
    pub(super) fn modem_data_rows<'view>(
        &'view self,
        modem: &'view Mobile,
    ) -> Vec<GroupIndicator<'view>> {
        let BearerTraffic::Counted { .. } = modem.traffic else {
            return Vec::new();
        };
        vec![
            ModemDataIndicator { modem }
                .indicator()
                .with_hover_card(Box::new(move |_| {
                    self.mobile_modems
                        .hover_card_with(ModemDataIndicator { modem }.hover_card())
                })),
        ]
    }
}
