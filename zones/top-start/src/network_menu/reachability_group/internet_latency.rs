use std::time::Duration;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    network_connectivity::icmp_internet_latency::{InternetLatency, InternetLatencySource},
};
use sottomano_toml_config::Config;
use uom::si::{f64::Ratio, ratio::ratio};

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
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum InternetRoundTripMessage {
    Latency(Result<InternetLatency, <InternetLatencySource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for InternetRoundTripMessage {
    fn from(message: NodeStateMessage) -> Self {
        InternetRoundTripMessage::State(message)
    }
}

impl InternetRoundTrip {
    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, InternetRoundTripMessage> {
        NodeValue::from(&self.latency).view(config, move |latency| {
            match latency.window.median_round_trip() {
                Some(round_trip) => Gauge::new(
                    Ratio::new::<ratio>(fraction_of_scale(round_trip)),
                    self.state.recovery.shown_look(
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
        })
    }
}

impl PanelNode for InternetRoundTrip {
    type Message = InternetRoundTripMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, InternetRoundTripMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, InternetRoundTripMessage> {
            IconGlyph::from(Phosphor::Timer(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.value_view(config, clock))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(self.value_view(config, clock))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, clock),
        }
    }

    fn update(
        &mut self,
        message: InternetRoundTripMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<InternetRoundTripMessage> {
        match message {
            InternetRoundTripMessage::Latency(delivery) => {
                self.latency.receive(delivery, clock);
                let Some(latency) = self.latency.get() else {
                    return NodeAction::None;
                };
                let alert = NodeAlert::from(probe_window_severity(
                    &latency.window,
                    config.panel_menus.network.reachability.latency,
                ));
                self.state
                    .raised(&alert, &self.name(), config, clock, parent_state)
            }
            InternetRoundTripMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<InternetRoundTripMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(InternetLatencySource {
                internet_host: config.panel_menus.network.reachability.latency_target,
            })
            .map(InternetRoundTripMessage::Latency),
        }
    }
}

impl CardedNode for InternetRoundTrip {
    fn name(&self) -> NodeName {
        NodeName::fixed(InternetLatencySource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            self.latency.section(|latency| SectionBody {
                caption: Caption::Captioned(
                    "Echo round trips every five seconds to a host on the internet, through \
                     whichever connection carries the traffic."
                        .into(),
                ),
                ..probe_window_section(
                    &latency.window,
                    config.panel_menus.network.reachability.latency,
                )
            })
        };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
