use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    time::Duration,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, SectionNode,
        panel_node::PanelNode,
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
    pub state: ChildState,
    pub latency: LatestSourceValue<InternetLatencySource>,
    pub sections: BTreeMap<InternetRoundTripSection, SectionNode<InternetRoundTrip>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InternetRoundTripSection {
    EchoProbes,
}

impl Default for InternetRoundTrip {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            latency: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                InternetRoundTripSection::EchoProbes,
                SectionNode::<InternetRoundTrip>::listed(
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
        }
    }
}

impl Display for InternetRoundTrip {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(InternetLatencySource::NAME)
    }
}

impl Index<InternetRoundTripSection> for InternetRoundTrip {
    type Output = SectionNode<InternetRoundTrip>;

    fn index(&self, section: InternetRoundTripSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for InternetRoundTrip {
    type ChildKey = InternetRoundTripSection;
    type Child = SectionNode<InternetRoundTrip>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ReachabilityInput<'parent>;
    type Message = ReachabilityIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = InternetRoundTripSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ReachabilityGroup> for InternetRoundTrip {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: ReachabilityInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ReachabilityIndicatorMessage> {
        IconGlyph::from(Phosphor::Timer(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: ReachabilityInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, ReachabilityIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.latency).view(config, |latency| {
            match latency.window.median_round_trip() {
                Some(round_trip) => Gauge::new(
                    Ratio::new::<ratio>(fraction_of_scale(round_trip)),
                    self.state.indicator().recovery.shown_look(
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
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ReachabilityIndicatorMessage>> {
        let ReachabilityIndicatorMessage::Latency(delivery) = message else {
            return NodeAction::None;
        };
        self.latency.receive(delivery, clock);
        match self.latency.get() {
            Some(latency) => self.state.indicator_mut().observed(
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
