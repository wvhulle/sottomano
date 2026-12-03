use sottomano_surfaces::{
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
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::host_machine_identity::hostname1_os_identity::{
    Chassis, OperatingSystemIdentity,
};
use sottomano_toml_config::severity::Severity;

use super::{
    LoginSessionBusRequest, LoginSessionGroup, LoginSessionInteraction, LoginSessionSource,
};
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
};

pub struct KernelIndicator<'view> {
    pub system: &'view OperatingSystemIdentity,
}

impl<'view> KernelIndicator<'view> {
    pub fn indicator(self) -> GroupIndicator<'view> {
        let glyph = DistributionIds {
            distribution_names: &self.system.distribution_ids,
        }
        .vendor_logo()
        .map_or_else(
            || Phosphor::LinuxLogo(Weight::Regular).into(),
            IconGlyph::from,
        );
        let label_text = self.system.kernel.clone();
        let label = if label_text.is_empty() {
            ReadoutLabel::Unlabeled
        } else {
            ReadoutLabel::Labeled(label_text)
        };
        GroupIndicator::glyph_only(
            "Kernel",
            glyph,
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        )
        .with_readout(IndicatorReadout {
            label,
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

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

impl LoginSessionGroup {
    pub(super) fn kernel_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.system
            .get()
            .map(|system| {
                KernelIndicator { system }
                    .indicator()
                    .with_hover_card(Box::new(move |_| {
                        self.system
                            .hover_card_with(KernelIndicator { system }.hover_card())
                    }))
                    .refreshed_by(LoginSessionInteraction::OnBuses(
                        LoginSessionBusRequest::Refresh(LoginSessionSource::OperatingSystem),
                    ))
            })
            .into_iter()
            .collect()
    }
}
