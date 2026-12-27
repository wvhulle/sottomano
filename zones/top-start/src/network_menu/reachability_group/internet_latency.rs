use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    time::Duration,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        ChildEvent, ChildState, IndexedIndicator, IndicatorNode, IndicatorState, Liveness,
        NodeAction, NodeValue, PressStates, SectionNode,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody},
        latest_source_value::LatestSourceValue,
    },
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    Source, network_connectivity::icmp_internet_latency::InternetLatencySource,
};
use sottomano_toml_config::Config;
use uom::si::{f64::Ratio, ratio::ratio};

use super::{ReachabilityGroup, ReachabilityIndicatorMessage, ReachabilityInput};
use crate::network_menu::echo_probe_window_rows::{probe_window_section, probe_window_severity};

const SCALE_START: Duration = Duration::from_millis(5);
const SCALE_END: Duration = Duration::from_millis(500);

fn fraction_of_scale(round_trip: Duration) -> f64 {
    let log_width_of_scale = (SCALE_END.as_secs_f64() / SCALE_START.as_secs_f64()).ln();
    let log_position = (round_trip.max(SCALE_START).as_secs_f64() / SCALE_START.as_secs_f64()).ln();
    (log_position / log_width_of_scale).clamp(0.0, 1.0)
}

pub struct InternetRoundTrip {
    pub latency: LatestSourceValue<InternetLatencySource>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InternetRoundTripSection {
    EchoProbes,
}

pub fn internet_round_trip_indicator()
-> IndexedIndicator<InternetRoundTrip, InternetRoundTripSection, (), ReachabilityGroup> {
    IndexedIndicator {
        node: InternetRoundTrip {
            latency: LatestSourceValue::default(),
        },
        sections: BTreeMap::from([(
            InternetRoundTripSection::EchoProbes,
            SectionNode::<InternetRoundTrip, ReachabilityGroup>::listed(
                InternetLatencySource::NAME,
                |node, _input, config, _clock| {
                    node.latency.section(|latency| SectionBody {
                        caption: Caption::Captioned(
                            "Echo round trips every five seconds to a host on the internet, \
                             through whichever connection carries the traffic."
                                .into(),
                        ),
                        ..probe_window_section(
                            &latency.window,
                            config.panel_menus.network.reachability.latency,
                        )
                    })
                },
            ),
        )]),
        press_states: PressStates::default(),
    }
}

impl Display for InternetRoundTrip {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(InternetLatencySource::NAME)
    }
}

impl IndicatorNode<ReachabilityGroup> for InternetRoundTrip {
    fn icon<'node>(
        &'node self,
        _input: ReachabilityInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ReachabilityIndicatorMessage> {
        IconGlyph::from(Phosphor::Timer(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: ReachabilityInput<'node>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, ReachabilityIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.latency).view(config, |latency| {
            match latency.window.median_round_trip() {
                Some(round_trip) => Gauge::new(
                    Ratio::new::<ratio>(fraction_of_scale(round_trip)),
                    state.recovery.shown_look(
                        StatusLook {
                            severity: probe_window_severity(
                                &latency.window,
                                config.panel_menus.network.reachability.latency,
                            ),
                            ..StatusLook::default()
                        },
                        clock,
                    ),
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .into(),
                None => Space::new().into(),
            }
        }))
    }

    fn update(
        &mut self,
        message: ReachabilityIndicatorMessage,
        _input: ReachabilityInput<'_>,
        state: &mut ChildState,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ReachabilityIndicatorMessage>> {
        let ReachabilityIndicatorMessage::Latency(delivery) = message else {
            return NodeAction::None;
        };
        self.latency.receive(delivery, clock);
        match self.latency.get() {
            Some(latency) => state.indicator_mut().observed(
                probe_window_severity(
                    &latency.window,
                    config.panel_menus.network.reachability.latency,
                ),
                config,
                clock,
            ),
            None => NodeAction::None,
        }
    }

    fn subscription(
        &self,
        _input: ReachabilityInput<'_>,
        liveness: Liveness,
        config: &Config,
    ) -> Subscription<ReachabilityIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(InternetLatencySource {
                internet_host: config.panel_menus.network.reachability.latency_target,
            })
            .map(ReachabilityIndicatorMessage::Latency),
        }
    }
}
