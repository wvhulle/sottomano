use std::time::Duration;

use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::{Section, SectionTitle, hover_card_source_delivery::HoverCard},
};
use sottomano_system_readings::{
    SnapshotSource, network_connectivity::icmp_internet_latency::InternetLatency,
};
use uom::si::{f64::Ratio, ratio::ratio};

use super::{
    ReachabilityBusRequest, ReachabilityGroup, ReachabilityGroupNode, ReachabilityInteraction,
};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::ReadoutGauge,
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        menu_routing::PanelMenusMessage,
        network_menu::echo_probe_window_rows::{probe_window_section, probe_window_severity},
    },
};

const INTERNET_LATENCY_GLYPH: Phosphor = Phosphor::Timer(Weight::Regular);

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

pub(super) fn internet_latency_indicator(latency: &InternetLatency) -> GroupIndicator<'_> {
    let base = GroupIndicator::glyph_only(
        InternetLatency::NAME,
        Phosphor::Timer(Weight::Regular).into(),
    )
    .with_severity(probe_window_severity(&latency.window))
    .with_hover_card(Box::new(move |_| internet_latency_hover_card(latency)));
    let gauge = match latency.window.median_round_trip() {
        Some(round_trip) => {
            let fill = Ratio::new::<ratio>(fraction_of_scale(round_trip));
            ReadoutGauge::Gauged { fill, live: fill }
        }
        None => ReadoutGauge::Ungauged,
    };
    base.with_gauge(gauge)
}

impl ReachabilityGroup {
    pub(super) fn internet_latency_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.latency.indicator_rows(
            |held_snapshot| {
                self.wired_internet_latency_indicator(internet_latency_indicator(held_snapshot))
                    .when_shown()
            },
            INTERNET_LATENCY_GLYPH.into(),
        )
    }

    fn wired_internet_latency_indicator<'view>(
        &'view self,
        latency_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        latency_indicator
            .with_hover_card(Box::new(move |_| {
                self.latency
                    .sections_described_by(internet_latency_hover_card)
            }))
            .refreshed_by(ReachabilityInteraction::OnBuses(
                ReachabilityBusRequest::Refresh,
            ))
    }
}

pub struct InternetLatencyRow<'model> {
    pub group: ReachabilityGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for InternetLatencyRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
