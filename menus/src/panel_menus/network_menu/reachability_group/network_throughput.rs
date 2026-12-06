use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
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
    ReachabilityBusRequest, ReachabilityGroup, ReachabilityInteraction, ReachabilityMessage,
    sqlite_daily_metered_traffic::{MeteredVolumeTotals, TransferTotals},
};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge},
    panel_node::{Held, Indicator, PanelNode, Refresh},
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

pub(super) fn throughput_hover_card(throughput: &Throughput) -> Vec<Section> {
    if throughput.interfaces.is_empty() {
        return vec![Section::new(
            "Rate",
            dictionary_table([LabeledValue::new("Interfaces", "none")]),
        )];
    }
    let rate_label = match throughput.direction {
        NetworkTrafficDirection::Upload => "Up",
        NetworkTrafficDirection::Download => "Down",
    };
    vec![Section::new(
        "Rate",
        dictionary_table(
            [
                LabeledValue::new(rate_label, Quantity::transfer_rate(throughput.rate)),
                LabeledValue::new("Peak", Quantity::transfer_rate(throughput.peak_rate)),
                LabeledValue::new("Interfaces", throughput.interfaces.join(", ")),
            ]
            .into_iter()
            .chain([LabeledValue::new(
                "Capacity",
                Quantity::transfer_rate(InformationRate::new::<megabyte_per_second>(
                    SCALE_END_MB_PER_S,
                )),
            )]),
        ),
    )]
}

pub(super) fn interface_throughput_hover_card(throughput: &InterfaceThroughput) -> Vec<Section> {
    vec![Section::new(
        "Rate",
        dictionary_table([
            LabeledValue::new("Down", Quantity::transfer_rate(throughput.down.rate)),
            LabeledValue::new("Up", Quantity::transfer_rate(throughput.up.rate)),
        ]),
    )]
}

impl ReachabilityGroup {
    pub(super) fn direction_hover_card(&self, throughput: &Throughput) -> Vec<Section> {
        let metered_section = self
            .throughput
            .get()
            .filter(|samples| samples.metering == Metering::Metered)
            .and_then(|_| self.metered_volume.displayed_totals())
            .map(|totals| metered_section(&totals, throughput.direction));
        self.throughput.hover_card_with(
            throughput_hover_card(throughput)
                .into_iter()
                .chain(metered_section)
                .collect(),
        )
    }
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

pub struct DirectionThroughput<'model> {
    pub reachability: &'model ReachabilityGroup,
    pub direction: NetworkTrafficDirection,
}

impl<'model> PanelNode<'model> for DirectionThroughput<'model> {
    type Message = ReachabilityMessage;
    type Interaction = ReachabilityInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(match self.direction {
            NetworkTrafficDirection::Upload => "Upload",
            NetworkTrafficDirection::Download => "Download",
        })
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            match self.direction {
                NetworkTrafficDirection::Upload => Phosphor::UploadSimple(Weight::Regular),
                NetworkTrafficDirection::Download => Phosphor::DownloadSimple(Weight::Regular),
            }
            .into(),
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let Some(samples) = self.reachability.throughput.get() else {
            return self
                .reachability
                .throughput
                .sections_described_by(interface_throughput_hover_card);
        };
        self.reachability
            .direction_hover_card(self.throughput(samples))
    }
}

impl DirectionThroughput<'_> {
    fn throughput<'samples>(&self, samples: &'samples InterfaceThroughput) -> &'samples Throughput {
        match self.direction {
            NetworkTrafficDirection::Download => &samples.down,
            NetworkTrafficDirection::Upload => &samples.up,
        }
    }
}

impl<'model> Indicator<'model> for DirectionThroughput<'model> {
    type Reading = InterfaceThroughput;

    fn reading(&self) -> Held<'model, InterfaceThroughput> {
        match self.direction {
            NetworkTrafficDirection::Download => Held::from(&self.reachability.throughput),
            NetworkTrafficDirection::Upload => {
                Held::from(&self.reachability.throughput).unlisted_while_absent()
            }
        }
    }

    fn readout(
        &self,
        samples: &'model InterfaceThroughput,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let throughput = self.throughput(samples);
        IndicatorReadout {
            gauge: ReadoutGauge::Gauged {
                fill: Ratio::new::<ratio>(f64::from(throughput.peak_fraction())),
                live: Ratio::new::<ratio>(f64::from(throughput.current_fraction())),
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        samples: &'model InterfaceThroughput,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            Cow::from(&self.name()),
            throughput_state(self.throughput(samples)),
        )
    }

    fn refresh(&self, _config: &Config) -> Refresh<ReachabilityMessage, ReachabilityInteraction> {
        Refresh::Interaction(ReachabilityInteraction::OnBuses(
            ReachabilityBusRequest::Refresh,
        ))
    }
}
