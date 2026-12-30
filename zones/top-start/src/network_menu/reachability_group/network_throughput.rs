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
    node_tree::{
        ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        interface_throughput::{
            InterfaceThroughput, InterfaceThroughputSource, LinkUsage, NetworkTrafficDirection,
            SCALE_END_MB_PER_S, Throughput,
        },
        network_manager_proxies::Metering,
    },
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{
    f64::{InformationRate, Ratio},
    information_rate::{kilobyte_per_second, megabyte_per_second},
    ratio::ratio,
};

use super::{
    ReachabilityGroup, ReachabilityIndicatorMessage, ReachabilityInput,
    sqlite_daily_metered_traffic::{MeteredVolumeTotals, TransferTotals},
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

fn metered_totals(input: ReachabilityInput<'_>) -> Option<MeteredVolumeTotals> {
    match input.throughput.get()?.metering {
        Metering::Metered => input.metered_volume.displayed_totals(),
        Metering::Unmetered => None,
    }
}

fn metered_direction_section(
    input: ReachabilityInput<'_>,
    direction: NetworkTrafficDirection,
) -> SectionBody {
    match metered_totals(input) {
        Some(totals) => metered_section(&totals, direction),
        None => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the connection is not metered".into()),
        },
    }
}

pub struct DirectionThroughput {
    pub state: ChildState,
    pub direction: NetworkTrafficDirection,
    pub sections: BTreeMap<DirectionThroughputSection, SectionNode<DirectionThroughput>>,
}

impl DirectionThroughput {
    fn throughput<'samples>(&self, samples: &'samples InterfaceThroughput) -> &'samples Throughput {
        match self.direction {
            NetworkTrafficDirection::Download => &samples.down,
            NetworkTrafficDirection::Upload => &samples.up,
        }
    }

    fn reading<'source>(
        &self,
        throughput: &'source LatestSourceValue<InterfaceThroughputSource>,
    ) -> NodeValue<'source, InterfaceThroughput> {
        match self.direction {
            NetworkTrafficDirection::Download => NodeValue::from(throughput),
            NetworkTrafficDirection::Upload => NodeValue::from(throughput).unlisted_while_missing(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DirectionThroughputSection {
    Rate,
    Metered,
}

impl From<NetworkTrafficDirection> for DirectionThroughput {
    fn from(direction: NetworkTrafficDirection) -> Self {
        Self {
            state: ChildState::default(),
            direction,
            sections: BTreeMap::from([
                (
                    DirectionThroughputSection::Rate,
                    SectionNode::<DirectionThroughput>::listed(
                        InterfaceThroughputSource::NAME,
                        |node, input, _config, _clock| {
                            input.throughput.section(|samples| {
                                throughput_rate_section(node.throughput(samples))
                            })
                        },
                    ),
                ),
                (
                    DirectionThroughputSection::Metered,
                    SectionNode::<DirectionThroughput> {
                        title: "Metered connection",
                        presence: |_node, input| match metered_totals(input) {
                            Some(_) => Presence::Listed,
                            None => Presence::Unlisted,
                        },
                        draw: |node, input, _config, _clock| {
                            input
                                .throughput
                                .section(|_| metered_direction_section(input, node.direction))
                        },
                    },
                ),
            ]),
        }
    }
}

impl Display for DirectionThroughput {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self.direction {
            NetworkTrafficDirection::Upload => "Upload",
            NetworkTrafficDirection::Download => "Download",
        })
    }
}

impl Index<DirectionThroughputSection> for DirectionThroughput {
    type Output = SectionNode<DirectionThroughput>;

    fn index(&self, section: DirectionThroughputSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DirectionThroughput {
    type ChildKey = DirectionThroughputSection;
    type Child = SectionNode<DirectionThroughput>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ReachabilityInput<'parent>;
    type Message = ReachabilityIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = DirectionThroughputSection> {
        self.sections.keys().copied()
    }
}

impl DirectionThroughput {
    const fn direction_glyph(&self) -> Phosphor {
        match self.direction {
            NetworkTrafficDirection::Upload => Phosphor::UploadSimple(Weight::Regular),
            NetworkTrafficDirection::Download => Phosphor::DownloadSimple(Weight::Regular),
        }
    }
}

impl IndicatorNode<ReachabilityGroup> for DirectionThroughput {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: ReachabilityInput<'_>, _clock: Clock) -> Presence {
        self.reading(input.throughput)
            .presence(|_| Presence::Listed)
    }

    fn node_glyph(&self) -> IconGlyph {
        self.direction_glyph().into()
    }

    fn icon<'node>(
        &'node self,
        input: ReachabilityInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ReachabilityIndicatorMessage> {
        let glyph = self.direction_glyph();
        let look = match input.throughput.get() {
            Some(samples) => throughput_state(self.throughput(samples)),
            None => StatusLook::default(),
        };
        status_glyph(glyph.into(), look, config.theme.font.icon_size_px)
    }

    fn value<'node>(
        &'node self,
        input: ReachabilityInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ReachabilityIndicatorMessage> {
        ControlledValue::Uncontrolled(self.reading(input.throughput).view(config, |samples| {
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
        }))
    }
}
