use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{ChildState, IndicatorNode, NodeValue, SectionNode, panel_node::PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    Source,
    disk_storage::disk_io_activity::{
        DiskActivity, DiskActivitySource, DiskTransfer, DiskTransferDirection,
    },
};
use sottomano_toml_config::Config;
use uom::si::{
    f64::{InformationRate, Ratio},
    information_rate::{gibibyte_per_second, kibibyte_per_second},
    ratio::ratio,
};

use super::disk_drive_card::{DiskDriveCard, DriveIndicatorMessage, DriveInput};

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

fn disk_transfer_section(transfer: &DiskTransfer) -> SectionBody {
    let rate_label = match transfer.direction {
        DiskTransferDirection::Read => "Read",
        DiskTransferDirection::Write => "Write",
    };
    SectionBody::from(dictionary_table([
        LabeledValue::new("Disk", transfer.disk.clone()),
        LabeledValue::new(rate_label, Quantity::transfer_rate(transfer.rate)),
        LabeledValue::new("Disk busy", Quantity::share(transfer.disk_busy)),
    ]))
}

pub struct DiskTransferRate {
    pub state: ChildState,
    pub direction: DiskTransferDirection,
    pub sections: BTreeMap<DiskTransferSection, SectionNode<DiskTransferRate>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiskTransferSection {
    Transfer,
}

impl From<DiskTransferDirection> for DiskTransferRate {
    fn from(direction: DiskTransferDirection) -> Self {
        Self {
            state: ChildState::default(),
            direction,
            sections: BTreeMap::from([(
                DiskTransferSection::Transfer,
                SectionNode::<DiskTransferRate>::listed(
                    DiskActivitySource::NAME,
                    |node, input, _config, _clock| {
                        input
                            .activity
                            .section(|activity| disk_transfer_section(node.transfer(activity)))
                    },
                ),
            )]),
        }
    }
}

impl Display for DiskTransferRate {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self.direction {
            DiskTransferDirection::Read => "Disk reads",
            DiskTransferDirection::Write => "Disk writes",
        })
    }
}

impl DiskTransferRate {
    fn transfer<'activity>(&self, activity: &'activity DiskActivity) -> &'activity DiskTransfer {
        match self.direction {
            DiskTransferDirection::Read => &activity.read,
            DiskTransferDirection::Write => &activity.write,
        }
    }

    fn look(&self, activity: &DiskActivity) -> StatusLook {
        if self.transfer(activity).rate <= background_rate() {
            StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            }
        } else {
            StatusLook::default()
        }
    }
}

impl Index<DiskTransferSection> for DiskTransferRate {
    type Output = SectionNode<DiskTransferRate>;

    fn index(&self, section: DiskTransferSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DiskTransferRate {
    type ChildKey = DiskTransferSection;
    type Child = SectionNode<DiskTransferRate>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = DriveInput<'parent>;
    type Message = DriveIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = DiskTransferSection> {
        self.sections.keys().copied()
    }
}

impl DiskTransferRate {
    const fn direction_glyph(&self) -> Phosphor {
        match self.direction {
            DiskTransferDirection::Read => Phosphor::TrayArrowUp(Weight::Regular),
            DiskTransferDirection::Write => Phosphor::TrayArrowDown(Weight::Regular),
        }
    }
}

impl IndicatorNode<DiskDriveCard> for DiskTransferRate {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        self.direction_glyph().into()
    }

    fn icon<'node>(
        &'node self,
        input: DriveInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, DriveIndicatorMessage> {
        let look = match input.activity.get() {
            Some(activity) => self.look(activity),
            None => StatusLook::default(),
        };
        IconGlyph::from(self.direction_glyph())
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        input: DriveInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, DriveIndicatorMessage> {
        let activity_value = match self.direction {
            DiskTransferDirection::Read => NodeValue::from(input.activity),
            DiskTransferDirection::Write => {
                NodeValue::from(input.activity).unlisted_while_missing()
            }
        };
        ControlledValue::Uncontrolled(activity_value.view(config, |activity| {
            Gauge::new(
                transfer_fill(self.transfer(activity)),
                self.look(activity),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        }))
    }
}
