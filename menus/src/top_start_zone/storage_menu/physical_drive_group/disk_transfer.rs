use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::disk_storage::disk_io_activity::{
    DiskActivity, DiskTransfer, DiskTransferDirection,
};
use sottomano_toml_config::Config;
use uom::si::{
    f64::{InformationRate, Ratio},
    information_rate::{gibibyte_per_second, kibibyte_per_second},
    ratio::ratio,
};

use super::disk_drive_card::DiskReadings;
use crate::group_indicators::{
    gauge::Gauge,
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
        PanelItem, PanelNode, PlacedReading,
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

fn disk_transfer_hover_card(transfer: &DiskTransfer) -> Vec<Section> {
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

pub fn transfer_row_name(direction: DiskTransferDirection) -> NodeName {
    NodeName::fixed(match direction {
        DiskTransferDirection::Read => "Disk reads",
        DiskTransferDirection::Write => "Disk writes",
    })
}

pub struct DiskTransferRate {
    pub direction: DiskTransferDirection,
    pub state: IndicatorState,
}

impl DiskTransferRate {
    fn transfer<'activity>(&self, activity: &'activity DiskActivity) -> &'activity DiskTransfer {
        match self.direction {
            DiskTransferDirection::Read => &activity.read,
            DiskTransferDirection::Write => &activity.write,
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        readings: &DiskReadings,
    ) -> Element<'node, NodeStateMessage> {
        let look = match readings.activity.get() {
            Some(activity) if self.transfer(activity).rate <= background_rate() => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
            Some(_) | None => StatusLook::default(),
        };

        IconGlyph::from(match self.direction {
            DiskTransferDirection::Read => Phosphor::TrayArrowUp(Weight::Regular),
            DiskTransferDirection::Write => Phosphor::TrayArrowDown(Weight::Regular),
        })
        .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        readings: &'node DiskReadings,
    ) -> Element<'node, NodeStateMessage> {
        let activity_value = match self.direction {
            DiskTransferDirection::Read => NodeValue::from(&readings.activity),
            DiskTransferDirection::Write => {
                NodeValue::from(&readings.activity).unlisted_while_missing()
            }
        };
        activity_value.view(config, |activity| {
            let transfer = self.transfer(activity);
            Gauge::new(
                transfer_fill(transfer),
                if transfer.rate <= background_rate() {
                    StatusLook {
                        activity: Activity::Off,
                        ..StatusLook::default()
                    }
                } else {
                    StatusLook::default()
                },
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        })
    }
}

impl PanelNode for DiskTransferRate {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, DiskReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, DiskReadings>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, input.reading))
                    .value(self.value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, input.reading))
                .value(self.value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.reading),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for DiskTransferRate {
    type CardInput<'input> = PlacedReading<'input, DiskReadings>;

    fn name(&self) -> NodeName {
        transfer_row_name(self.direction)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            readings
                .activity
                .sections_described_by(|activity| disk_transfer_hover_card(self.transfer(activity)))
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
