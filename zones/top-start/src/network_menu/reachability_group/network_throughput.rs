use std::iter::once;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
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
        InterfaceThroughput, InterfaceThroughputSource, LinkUsage, NetworkTrafficDirection,
        SCALE_END_MB_PER_S, Throughput,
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
    metered_volume_tally::MeteredVolumeTally,
    sqlite_daily_metered_traffic::{MeteredVolumeTotals, TransferTotals},
};

pub const METERED_CONNECTION_TITLE: &str = "Metered connection";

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

fn throughput_rate_section(throughput: &Throughput) -> SectionBody {
    if throughput.interfaces.is_empty() {
        return SectionBody::from(dictionary_table([LabeledValue::new("Interfaces", "none")]));
    }
    let rate_label = match throughput.direction {
        NetworkTrafficDirection::Upload => "Up",
        NetworkTrafficDirection::Download => "Down",
    };
    SectionBody::from(dictionary_table([
        LabeledValue::new(rate_label, Quantity::transfer_rate(throughput.rate)),
        LabeledValue::new("Peak", Quantity::transfer_rate(throughput.peak_rate)),
        LabeledValue::new("Interfaces", throughput.interfaces.join(", ")),
        LabeledValue::new(
            "Capacity",
            Quantity::transfer_rate(InformationRate::new::<megabyte_per_second>(
                SCALE_END_MB_PER_S,
            )),
        ),
    ]))
}

fn metered_section(
    totals: &MeteredVolumeTotals,
    direction: NetworkTrafficDirection,
) -> SectionBody {
    let in_direction = |transferred: TransferTotals| match direction {
        NetworkTrafficDirection::Download => transferred.received,
        NetworkTrafficDirection::Upload => transferred.sent,
    };
    SectionBody::from(dictionary_table([
        LabeledValue::new("Today", Quantity::size(in_direction(totals.today))),
        LabeledValue::new("This cycle", Quantity::size(in_direction(totals.cycle))),
        LabeledValue::new(
            "Counted since",
            totals.counting_since.format("%-d %b %Y").to_string(),
        ),
    ]))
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

    fn value<'source>(
        &self,
        throughput: &'source LatestSourceValue<InterfaceThroughputSource>,
    ) -> NodeValue<'source, InterfaceThroughput> {
        match self.direction {
            NetworkTrafficDirection::Download => NodeValue::from(throughput),
            NetworkTrafficDirection::Upload => NodeValue::from(throughput).unlisted_while_missing(),
        }
    }

    pub fn presence(&self, throughput: &LatestSourceValue<InterfaceThroughputSource>) -> Presence {
        match self.value(throughput) {
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Listed,
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        throughput: &LatestSourceValue<InterfaceThroughputSource>,
    ) -> Element<'node, NodeStateMessage> {
        let glyph = match self.direction {
            NetworkTrafficDirection::Upload => Phosphor::UploadSimple(Weight::Regular),
            NetworkTrafficDirection::Download => Phosphor::DownloadSimple(Weight::Regular),
        };
        let look = match throughput.get() {
            Some(samples) => throughput_state(self.throughput(samples)),
            None => StatusLook::default(),
        };
        status_glyph(glyph.into(), look, config.theme.font.icon_size_px)
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        throughput: &'node LatestSourceValue<InterfaceThroughputSource>,
    ) -> Element<'node, NodeStateMessage> {
        self.value(throughput).view(config, |samples| {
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
    type FromParent<'parent> = ThroughputFromParent<'parent>;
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
                    .icon(move |_engagement| self.icon_view(config, from_parent.throughput))
                    .value(self.value_view(config, from_parent.throughput))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(self.icon_view(config, from_parent.throughput))
                    .value(self.value_view(config, from_parent.throughput))
                    .view(&self.state, parent_state, config)
            }
            DrawPlacement::Handle(_) => self.value_view(config, from_parent.throughput),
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

#[derive(Clone, Copy)]
pub struct ThroughputFromParent<'parent> {
    pub throughput: &'parent LatestSourceValue<InterfaceThroughputSource>,
    pub metered_volume: &'parent MeteredVolumeTally,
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
        let metered = from_parent
            .throughput
            .get()
            .and_then(|samples| match samples.metering {
                Metering::Metered => from_parent.metered_volume.displayed_totals().map(|totals| {
                    from_parent
                        .throughput
                        .titled_section(METERED_CONNECTION_TITLE, |_| {
                            metered_section(&totals, self.throughput(samples).direction)
                        })
                }),
                Metering::Unmetered => None,
            });
        let rate = from_parent
            .throughput
            .section(|samples| throughput_rate_section(self.throughput(samples)));
        self.gestures(config, from_parent)
            .hover_card(once(rate).chain(metered))
    }
}
