use chrono_tz::Tz;
use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Space, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage, PanelNode,
    PinState, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::{background_work::polled_subscription, clock::Clock},
    hover_cards::{IndicatorKey, latest_source_value::LatestSourceValue},
    indicator_group_identity::IndicatorGroupIdentity,
};
use sottomano_toml_config::Config;

use super::zone_clock::{ZoneClock, ZoneClockMessage, ZoneTimeSource, zone_clock_name};

pub struct ZoneClocks {
    pub group: IndicatorGroupIdentity,
    pub clocks: Vec<ZoneClock>,
    pub restored: RestoredStates,
}

#[derive(Debug, Clone)]
pub enum ZoneClocksMessage {
    Instance(Tz, ZoneClockMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ZoneClocksMessage {
    fn from(message: NodeStateMessage) -> Self {
        ZoneClocksMessage::State(message)
    }
}

fn instance_message(
    zone: Tz,
) -> impl Fn(ZoneClockMessage) -> ZoneClocksMessage + Clone + Send + 'static {
    move |message| ZoneClocksMessage::Instance(zone, message)
}

impl ZoneClocks {
    #[must_use]
    pub fn new(group: IndicatorGroupIdentity, config: &Config) -> Self {
        let mut zone_clocks = Self {
            group,
            clocks: Vec::new(),
            restored: RestoredStates::default(),
        };
        zone_clocks.reconcile(config);
        zone_clocks
    }

    fn reconcile(&mut self, config: &Config) {
        let zones = &config.calendar.other_time_zones;
        self.clocks
            .retain(|zone_clock| zones.contains(&zone_clock.zone));
        let added: Vec<ZoneClock> = zones
            .iter()
            .filter(|zone| {
                !self
                    .clocks
                    .iter()
                    .any(|zone_clock| zone_clock.zone == **zone)
            })
            .map(|zone| {
                let mut row_state = IndicatorState::from(IndicatorKey {
                    group: self.group.clone(),
                    name: (&zone_clock_name(*zone)).into(),
                });
                self.restored.prepare(&mut row_state);
                ZoneClock {
                    zone: *zone,
                    time: LatestSourceValue::default(),
                    state: row_state,
                }
            })
            .collect();
        self.clocks.extend(added);
    }
}

impl ZoneClocks {
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        group_state: &'node GroupState,
    ) -> Vec<MenuItem<'node, ZoneClocksMessage>> {
        self.clocks
            .iter()
            .map(|zone_clock| {
                zone_clock.state.menu_item(
                    zone_clock
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            (),
                            group_state,
                        )
                        .map(instance_message(zone_clock.zone)),
                    group_state,
                )
            })
            .collect()
    }
}

impl PanelNode for ZoneClocks {
    type Message = ZoneClocksMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ZoneClocksMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => {
                Column::with_children(self.clocks.iter().map(|zone_clock| {
                    zone_clock
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            (),
                            parent_state,
                        )
                        .map(instance_message(zone_clock.zone))
                }))
                .into()
            }
            DrawPlacement::PanelItem => row(self
                .clocks
                .iter()
                .filter(|zone_clock| {
                    zone_clock.state.effective_pin(parent_state) == PinState::Pinned
                })
                .map(|zone_clock| {
                    zone_clock
                        .view(config, clock, DrawPlacement::PanelItem, (), parent_state)
                        .map(instance_message(zone_clock.zone))
                }))
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: ZoneClocksMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ZoneClocksMessage> {
        self.reconcile(config);
        match message {
            ZoneClocksMessage::Instance(zone, message) => {
                let Some(zone_clock) = self
                    .clocks
                    .iter_mut()
                    .find(|zone_clock| zone_clock.zone == zone)
                else {
                    return NodeAction::None;
                };
                zone_clock
                    .update(message, config, clock, parent_state)
                    .map(instance_message(zone))
            }
            ZoneClocksMessage::State(message) => {
                self.restored.update(&message);
                NodeAction::Batch(
                    self.clocks
                        .iter_mut()
                        .map(|zone_clock| {
                            zone_clock
                                .update(
                                    ZoneClockMessage::State(message.clone()),
                                    config,
                                    clock,
                                    parent_state,
                                )
                                .map(instance_message(zone_clock.zone))
                        })
                        .collect(),
                )
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<ZoneClocksMessage> {
        Subscription::batch(
            self.clocks
                .iter()
                .filter(|zone_clock| zone_clock.state.liveness(parent_state) != Liveness::Closed)
                .map(|zone_clock| {
                    polled_subscription(ZoneTimeSource {
                        zone: zone_clock.zone,
                    })
                    .with(zone_clock.zone)
                    .map(|(zone, delivery)| {
                        ZoneClocksMessage::Instance(zone, ZoneClockMessage::Time(delivery))
                    })
                }),
        )
    }
}
