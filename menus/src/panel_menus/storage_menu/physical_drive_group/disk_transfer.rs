use std::borrow::Cow;

use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::disk_storage::{
    block_filesystem_mounts::KernelDevice,
    disk_io_activity::{DiskActivity, DiskTransfer, DiskTransferDirection},
};
use sottomano_toml_config::Config;
use uom::si::{
    f64::{InformationRate, Ratio},
    information_rate::{gibibyte_per_second, kibibyte_per_second},
    ratio::ratio,
};

use super::PhysicalDiskSamples;
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::storage_menu::physical_drive_group::{
        DriveInteraction, DriveMessage, DriveSource,
    },
};

const BACKGROUND_TRANSFER_KIB_PER_S: f64 = 64.0;
const SCALE_END_GIB_PER_S: f64 = 4.0;

fn background_rate() -> InformationRate {
    InformationRate::new::<kibibyte_per_second>(BACKGROUND_TRANSFER_KIB_PER_S)
}

fn transfer_fill(transfer: &DiskTransfer) -> Ratio {
    let scale_start = background_rate();
    let scale_end = InformationRate::new::<gibibyte_per_second>(SCALE_END_GIB_PER_S);
    if transfer.rate <= scale_start {
        return Ratio::new::<ratio>(0.0);
    }
    let scale_width = (scale_end / scale_start).get::<ratio>().ln();
    let position = (transfer.rate / scale_start).get::<ratio>().ln();
    Ratio::new::<ratio>((position / scale_width).clamp(0.0, 1.0))
}

pub(crate) fn disk_transfer_hover_card(transfer: &DiskTransfer) -> Vec<Section> {
    let rate_label = match transfer.direction {
        DiskTransferDirection::Read => "Read",
        DiskTransferDirection::Write => "Write",
    };
    vec![Section::new(
        "Throughput",
        dictionary_table([
            LabeledValue::new("Disk", transfer.disk.clone()),
            LabeledValue::new(rate_label, Quantity::transfer_rate(transfer.rate)),
            LabeledValue::new("Disk busy", Quantity::share(transfer.disk_busy)),
        ]),
    )]
}

pub struct DiskTransferRate<'model> {
    pub disk: &'model KernelDevice,
    pub samples: &'model PhysicalDiskSamples,
    pub direction: DiskTransferDirection,
}

impl<'model> PanelNode<'model> for DiskTransferRate<'model> {
    type Message = DriveMessage;
    type Interaction = DriveInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(match self.direction {
            DiskTransferDirection::Read => "Disk reads",
            DiskTransferDirection::Write => "Disk writes",
        })
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            match self.direction {
                DiskTransferDirection::Read => Phosphor::TrayArrowUp(Weight::Regular),
                DiskTransferDirection::Write => Phosphor::TrayArrowDown(Weight::Regular),
            }
            .into(),
        )
    }

    fn source(&self, _config: &Config) -> Subscription<DriveMessage> {
        snapshot_subscription::<DiskActivity>(self.disk.clone())
            .with(self.disk.clone())
            .map(|(disk, sample)| DriveMessage::DiskActivity(disk, sample))
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.samples
            .activity
            .sections_described_by(|activity| disk_transfer_hover_card(self.transfer(activity)))
    }
}

impl DiskTransferRate<'_> {
    fn transfer<'activity>(&self, activity: &'activity DiskActivity) -> &'activity DiskTransfer {
        match self.direction {
            DiskTransferDirection::Read => &activity.read,
            DiskTransferDirection::Write => &activity.write,
        }
    }
}

impl<'model> Indicator<'model> for DiskTransferRate<'model> {
    type Reading = DiskActivity;

    fn reading(&self) -> Held<'model, DiskActivity> {
        match self.direction {
            DiskTransferDirection::Read => Held::from(&self.samples.activity),
            DiskTransferDirection::Write => {
                Held::from(&self.samples.activity).unlisted_while_absent()
            }
        }
    }

    fn readout(
        &self,
        activity: &'model DiskActivity,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let fill = transfer_fill(self.transfer(activity));
        IndicatorReadout {
            gauge: ReadoutGauge::Gauged { fill, live: fill },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        activity: &'model DiskActivity,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            Cow::from(&self.name()),
            if self.transfer(activity).rate <= background_rate() {
                StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                }
            } else {
                StatusLook::default()
            },
        )
    }

    fn refresh(&self, _config: &Config) -> Refresh<DriveMessage, DriveInteraction> {
        Refresh::Interaction(DriveInteraction::Refresh(DriveSource::Activity(
            self.disk.name.clone(),
        )))
    }
}
