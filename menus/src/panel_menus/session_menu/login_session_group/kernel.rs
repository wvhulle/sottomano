use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
        vendor_logo::{DistributionIds, VendorLogo},
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::host_machine_identity::hostname1_os_identity::{
    Chassis, OperatingSystemIdentity,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct KernelIndicator<'view> {
    pub system: &'view OperatingSystemIdentity,
}

impl KernelIndicator<'_> {
    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            SectionTitle::captioned(
                "Host and kernel under this session",
                "The kernel drives this host's hardware and runs every process above it; a new \
                 version takes effect after a reboot.",
            ),
            dictionary_table(
                [
                    Some(LabeledValue::new("Host", self.system.hostname.clone())),
                    Some(LabeledValue::new("Kernel", self.system.kernel.clone())),
                    Some(LabeledValue::new(
                        "OS",
                        self.system.operating_system.clone(),
                    )),
                    match self.system.chassis {
                        Chassis::Undetermined => None,
                        known_chassis => {
                            Some(LabeledValue::new("Chassis", known_chassis.stored_name()))
                        }
                    },
                    Some(LabeledValue::new(
                        "Wiki",
                        ValueCell::BrandedLink {
                            label: "Kernel".to_owned(),
                            url: "https://wiki.archlinux.org/title/Kernel".to_owned(),
                            glyph: SimpleIcon::ArchLinux.into(),
                        },
                    )),
                ]
                .into_iter()
                .flatten(),
            ),
        )]
    }
}

impl<'model> PanelNode<'model> for KernelIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from("Kernel"))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph = DistributionIds {
            distribution_names: &self.system.distribution_ids,
        }
        .vendor_logo()
        .map_or_else(
            || Phosphor::LinuxLogo(Weight::Regular).into(),
            IconGlyph::from,
        );
        let glyph: IconGlyph = glyph;
        NodeIcon::Glyph(glyph)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for KernelIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let label_text = self.system.kernel.clone();
        let label = if label_text.is_empty() {
            ReadoutLabel::Unlabeled
        } else {
            ReadoutLabel::Labeled(label_text)
        };
        IndicatorReadout {
            label,
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}
