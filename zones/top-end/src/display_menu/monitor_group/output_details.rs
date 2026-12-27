use std::collections::HashMap;

use sottomano_compositor_model::compositor_output_facts::{
    EdidProductText, OutputInfo, OutputMode, OutputModeReport,
};
use sottomano_surfaces::{
    hover_cards::{
        value_cells::LabeledValue,
        vendor_logo::{PnpManufacturerName, VendorLogo},
    },
    localized_text::localized_quantities::{DisplayUnit, Quantity},
};
use sottomano_system_readings::screen_brightness_color::clightd_backlight::{
    Backlight, BacklightKind,
};

const INTERNAL_CONNECTOR_PREFIXES: [&str; 3] = ["eDP", "LVDS", "DSI"];

pub struct ConnectedOutput<'view> {
    pub connector: &'view str,
    pub info: &'view OutputInfo,
}

#[derive(Clone, Copy)]
pub enum OutputFacts<'view> {
    Reported(&'view HashMap<String, OutputInfo>),
    OutsideView,
}

impl<'view> ConnectedOutput<'view> {
    pub fn driving(backlight: &Backlight, output_facts: OutputFacts<'view>) -> Option<Self> {
        let OutputFacts::Reported(outputs) = output_facts else {
            return None;
        };
        outputs
            .iter()
            .find(|(connector, info)| match backlight.kind {
                BacklightKind::Internal => INTERNAL_CONNECTOR_PREFIXES
                    .iter()
                    .any(|prefix| connector.starts_with(prefix)),
                BacklightKind::External => {
                    matches!(&info.serial, EdidProductText::Reported(serial) if *serial == backlight.serial)
                }
            })
            .map(|(connector, info)| Self { connector, info })
    }

    pub fn entries(&self) -> Vec<LabeledValue> {
        let mut entries = vec![LabeledValue::new("Output", self.connector)];
        if let OutputModeReport::Current(OutputMode {
            width,
            height,
            refresh_hz,
        }) = self.info.mode
        {
            entries.push(LabeledValue::new("Resolution", format!("{width}x{height}")));
            entries.push(LabeledValue::new(
                "Refresh",
                Quantity::measured(refresh_hz, DisplayUnit::Hertz, 2),
            ));
        }
        entries.push(LabeledValue::new(
            "Scale",
            Quantity::measured(self.info.scale, DisplayUnit::Unitless, 2),
        ));
        entries
    }
}

impl ConnectedOutput<'_> {
    pub fn hardware_entries(&self) -> Vec<LabeledValue> {
        let mut entries = Vec::new();
        if let EdidProductText::Reported(make) = &self.info.make {
            entries.push(LabeledValue::logo_prefixed(
                "Make",
                PnpManufacturerName {
                    manufacturer_name: make,
                }
                .vendor_logo(),
                make.as_str(),
            ));
        }
        for (key, value) in [("Model", &self.info.model), ("Serial", &self.info.serial)] {
            if let EdidProductText::Reported(value) = value {
                entries.push(LabeledValue::new(key, value.as_str()));
            }
        }
        entries
    }
}
