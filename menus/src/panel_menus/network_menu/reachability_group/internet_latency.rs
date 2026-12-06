use std::time::Duration;

use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::{Section, SectionTitle},
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::{
    SnapshotSource, network_connectivity::icmp_internet_latency::InternetLatency,
};
use sottomano_toml_config::Config;
use uom::si::{f64::Ratio, ratio::ratio};

use super::{
    ReachabilityBusRequest, ReachabilityGroup, ReachabilityInteraction, ReachabilityMessage,
};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::network_menu::echo_probe_window_rows::{
        probe_window_section, probe_window_severity,
    },
};

const SCALE_START: Duration = Duration::from_millis(5);
const SCALE_END: Duration = Duration::from_millis(500);

fn fraction_of_scale(round_trip: Duration) -> f64 {
    let log_width_of_scale = (SCALE_END.as_secs_f64() / SCALE_START.as_secs_f64()).ln();
    let log_position = (round_trip.max(SCALE_START).as_secs_f64() / SCALE_START.as_secs_f64()).ln();
    (log_position / log_width_of_scale).clamp(0.0, 1.0)
}

pub(super) fn internet_latency_hover_card(latency: &InternetLatency) -> Vec<Section> {
    vec![probe_window_section(
        SectionTitle::captioned(
            "Ping",
            "Echo round trips every five seconds to a host on the internet, through whichever \
             connection carries the traffic.",
        ),
        &latency.window,
    )]
}

pub struct InternetRoundTrip<'model> {
    pub reachability: &'model ReachabilityGroup,
}

impl<'model> PanelNode<'model> for InternetRoundTrip<'model> {
    type Message = ReachabilityMessage;
    type Interaction = ReachabilityInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(InternetLatency::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Timer(Weight::Regular).into())
    }

    fn source(&self, config: &Config) -> Subscription<ReachabilityMessage> {
        snapshot_subscription::<InternetLatency>(
            config.panel_menus.network.reachability.latency_target,
        )
        .map(ReachabilityMessage::Latency)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.reachability
            .latency
            .sections_described_by(internet_latency_hover_card)
    }
}

impl<'model> Indicator<'model> for InternetRoundTrip<'model> {
    type Reading = InternetLatency;

    fn reading(&self) -> Held<'model, InternetLatency> {
        Held::from(&self.reachability.latency)
    }

    fn readout(
        &self,
        latency: &'model InternetLatency,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            gauge: match latency.window.median_round_trip() {
                Some(round_trip) => {
                    let fill = Ratio::new::<ratio>(fraction_of_scale(round_trip));
                    ReadoutGauge::Gauged { fill, live: fill }
                }
                None => ReadoutGauge::Ungauged,
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        latency: &'model InternetLatency,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::of_severity(
            InternetLatency::NAME,
            probe_window_severity(&latency.window),
        )
    }

    fn refresh(&self, _config: &Config) -> Refresh<ReachabilityMessage, ReachabilityInteraction> {
        Refresh::Interaction(ReachabilityInteraction::OnBuses(
            ReachabilityBusRequest::Refresh,
        ))
    }
}
