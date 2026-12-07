use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::network_connectivity::{
    interface_throughput::{
        InterfaceThroughput, LinkUsage, NetworkTrafficDirection, SCALE_END_MB_PER_S, Throughput,
    },
    network_manager_proxies::Metering,
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{
    f64::{InformationRate, Ratio},
    information_rate::{kilobyte_per_second, megabyte_per_second},
    ratio::ratio,
};

use super::{
    ReachabilityReadings,
    sqlite_daily_metered_traffic::{MeteredVolumeTotals, TransferTotals},
};
use crate::group_indicators::{
    gauge::Gauge,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode, Presence,
    },
};

const HI_RES_AUDIO_STREAM_KB_PER_S: f64 = 1_152.0;
const HI_RES_VIDEO_STREAM_KB_PER_S: f64 = 3_125.0;

fn severity(throughput: &Throughput) -> Severity {
    if throughput.link_usage() == LinkUsage::Idle {
        Severity::Normal
    } else if throughput.peak_rate
        < InformationRate::new::<kilobyte_per_second>(HI_RES_AUDIO_STREAM_KB_PER_S)
    {
        Severity::Critical
    } else if throughput.peak_rate
        < InformationRate::new::<kilobyte_per_second>(HI_RES_VIDEO_STREAM_KB_PER_S)
    {
        Severity::Warning
    } else {
        Severity::Normal
    }
}

fn throughput_state(throughput: &Throughput) -> StatusLook {
    let severity = severity(throughput);
    if throughput.interfaces.is_empty()
        || (throughput.link_usage() == LinkUsage::Idle && severity == Severity::Normal)
    {
        StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        }
    } else {
        StatusLook {
            severity,
            ..StatusLook::default()
        }
    }
}

fn throughput_rate_section(throughput: &Throughput) -> Section {
    if throughput.interfaces.is_empty() {
        return Section::new(
            "Rate",
            dictionary_table([LabeledValue::new("Interfaces", "none")]),
        );
    }
    let rate_label = match throughput.direction {
        NetworkTrafficDirection::Upload => "Up",
        NetworkTrafficDirection::Download => "Down",
    };
    Section::new(
        "Rate",
        dictionary_table([
            LabeledValue::new(rate_label, Quantity::transfer_rate(throughput.rate)),
            LabeledValue::new("Peak", Quantity::transfer_rate(throughput.peak_rate)),
            LabeledValue::new("Interfaces", throughput.interfaces.join(", ")),
            LabeledValue::new(
                "Capacity",
                Quantity::transfer_rate(InformationRate::new::<megabyte_per_second>(
                    SCALE_END_MB_PER_S,
                )),
            ),
        ]),
    )
}

fn metered_section(totals: &MeteredVolumeTotals, direction: NetworkTrafficDirection) -> Section {
    let in_direction = |transferred: TransferTotals| match direction {
        NetworkTrafficDirection::Download => transferred.received,
        NetworkTrafficDirection::Upload => transferred.sent,
    };
    Section::new(
        "Metered connection",
        dictionary_table([
            LabeledValue::new("Today", Quantity::size(in_direction(totals.today))),
            LabeledValue::new("This cycle", Quantity::size(in_direction(totals.cycle))),
            LabeledValue::new(
                "Counted since",
                totals.counting_since.format("%-d %b %Y").to_string(),
            ),
        ]),
    )
}

pub struct DirectionThroughput {
    pub direction: NetworkTrafficDirection,
    pub state: IndicatorState,
}

impl DirectionThroughput {
    fn throughput<'samples>(&self, samples: &'samples InterfaceThroughput) -> &'samples Throughput {
        match self.direction {
            NetworkTrafficDirection::Download => &samples.down,
            NetworkTrafficDirection::Upload => &samples.up,
        }
    }

    fn value<'readings>(
        &self,
        readings: &'readings ReachabilityReadings,
    ) -> NodeValue<'readings, InterfaceThroughput> {
        match self.direction {
            NetworkTrafficDirection::Download => NodeValue::from(&readings.throughput),
            NetworkTrafficDirection::Upload => {
                NodeValue::from(&readings.throughput).unlisted_while_missing()
            }
        }
    }

    pub fn presence(&self, readings: &ReachabilityReadings) -> Presence {
        match self.value(readings) {
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Listed,
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        readings: &ReachabilityReadings,
    ) -> Element<'node, NodeStateMessage> {
        let glyph = match self.direction {
            NetworkTrafficDirection::Upload => Phosphor::UploadSimple(Weight::Regular),
            NetworkTrafficDirection::Download => Phosphor::DownloadSimple(Weight::Regular),
        };
        let look = match readings.throughput.get() {
            Some(samples) => throughput_state(self.throughput(samples)),
            None => StatusLook::default(),
        };
        status_glyph(glyph.into(), look, config.theme.font.icon_size_px)
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        readings: &'node ReachabilityReadings,
    ) -> Element<'node, NodeStateMessage> {
        self.value(readings).view(config, |samples| {
            let throughput = self.throughput(samples);
            Gauge::new(
                Ratio::new::<ratio>(f64::from(throughput.peak_fraction())),
                throughput_state(throughput),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .live(Ratio::new::<ratio>(f64::from(
                throughput.current_fraction(),
            )))
            .into()
        })
    }
}

impl PanelNode for DirectionThroughput {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent ReachabilityReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, from_parent))
                    .value(self.value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, from_parent))
                .value(self.value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for DirectionThroughput {
    fn name(&self) -> NodeName {
        NodeName::fixed(match self.direction {
            NetworkTrafficDirection::Upload => "Upload",
            NetworkTrafficDirection::Download => "Download",
        })
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent;
        let sections = {
            readings.throughput.sections_described_by(|samples| {
                let throughput = self.throughput(samples);
                let metered = match samples.metering {
                    Metering::Metered => readings
                        .metered_volume
                        .displayed_totals()
                        .map(|totals| metered_section(&totals, throughput.direction))
                        .into_iter()
                        .collect(),
                    Metering::Unmetered => Vec::new(),
                };
                [throughput_rate_section(throughput)]
                    .into_iter()
                    .chain(metered)
                    .collect()
            })
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
