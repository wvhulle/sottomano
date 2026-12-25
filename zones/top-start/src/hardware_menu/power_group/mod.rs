use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, Space, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    AlertDeclaration, BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness,
    NodeAction, NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::{AlertWatch, HoverCard},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    battery_power_profiles::{
        battery_time_forecast::ChargeCurve,
        upower_battery_state::{Battery, BatterySource},
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    battery_charge::{BatteryCharge, CHARGE_INDICATOR_NAME},
    battery_time::{
        BatteryTimeIndicator, TIME_LEFT_INDICATOR_NAME,
        battery_time_left::{BatteryTimeLeft, BatteryTimeLeftMessage},
    },
    power_flow::{POWER_FLOW_INDICATOR_NAME, PowerFlow, PowerFlowMessage},
    power_profile::{
        POWER_PROFILE_NAME, PowerProfile, PowerProfileMessage,
        power_profile_control::PowerProfileControl,
    },
};

mod battery_charge;
mod battery_delivery;
mod battery_time;
mod charger_connection;
mod charger_notices;
mod estimate_columns;
mod power_flow;
mod power_profile;
mod sample_spacing;

#[derive(Clone, Copy)]
pub struct PowerRowFromParent<'parent> {
    pub battery: &'parent LatestSourceValue<BatterySource>,
    pub charge_curve: &'parent BatteryTimeIndicator,
    pub profile: &'parent PowerProfileControl,
}

pub struct PowerGroup {
    pub battery: LatestSourceValue<BatterySource>,
    pub charge_curve: BatteryTimeIndicator,
    pub power_profile: PowerProfile,
    pub battery_charge: BatteryCharge,
    pub power_flow: PowerFlow,
    pub battery_time_left: BatteryTimeLeft,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum PowerMessage {
    Battery(Result<Battery, <BatterySource as Source>::SourceError>),
    ChargeCurveLoaded(Box<ChargeCurve>),
    PowerProfile(PowerProfileMessage),
    BatteryCharge(NodeStateMessage),
    PowerFlow(PowerFlowMessage),
    BatteryTimeLeft(BatteryTimeLeftMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for PowerMessage {
    fn from(message: NodeStateMessage) -> Self {
        PowerMessage::State(message)
    }
}

impl Default for PowerGroup {
    fn default() -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Power))
        };
        let alerting_state = |name| IndicatorState {
            alerting: AlertDeclaration::Declared,
            ..IndicatorState::from(state.row_key(&NodeName::fixed(name)))
        };
        Self {
            system_bus: BusLink::Connecting,
            battery: LatestSourceValue::default(),
            charge_curve: BatteryTimeIndicator::default(),
            power_profile: PowerProfile {
                system_bus: BusLink::Connecting,
                profile: PowerProfileControl::default(),
                cpu_tuning: LatestSourceValue::default(),
                state: alerting_state(POWER_PROFILE_NAME),
            },
            battery_charge: BatteryCharge {
                state: alerting_state(CHARGE_INDICATOR_NAME),
            },
            power_flow: PowerFlow {
                charger: LatestSourceValue::default(),
                state: alerting_state(POWER_FLOW_INDICATOR_NAME),
            },
            battery_time_left: BatteryTimeLeft {
                state: IndicatorState {
                    default_watch: AlertWatch::Watched,
                    ..alerting_state(TIME_LEFT_INDICATOR_NAME)
                },
            },
            state,
        }
    }
}

impl PowerGroup {
    fn row_input(&self) -> PowerRowFromParent<'_> {
        PowerRowFromParent {
            battery: &self.battery,
            charge_curve: &self.charge_curve,
            profile: &self.power_profile.profile,
        }
    }

    fn icon_view<'node>(&self, config: &Config, clock: Clock) -> Element<'node, PowerMessage> {
        match self.battery {
            LatestSourceValue::Current { .. } | LatestSourceValue::Stale { .. } => {
                self.battery_charge.icon_view(config, &self.battery, clock)
            }
            LatestSourceValue::Awaiting
            | LatestSourceValue::InputsMissing
            | LatestSourceValue::Absent(_)
            | LatestSourceValue::Failed(_) => IconGlyph::from(Phosphor::Plug(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, PowerMessage> {
        match (&self.battery, place) {
            (LatestSourceValue::Current { .. } | LatestSourceValue::Stale { .. }, _) => {
                self.battery_charge.value_view(config, &self.battery, clock)
            }
            (
                LatestSourceValue::Awaiting
                | LatestSourceValue::InputsMissing
                | LatestSourceValue::Absent(_)
                | LatestSourceValue::Failed(_),
                DrawPlacement::PanelItem,
            ) => self
                .power_profile
                .panel_view(config)
                .map(PowerMessage::PowerProfile),
            (
                LatestSourceValue::Awaiting
                | LatestSourceValue::InputsMissing
                | LatestSourceValue::Absent(_)
                | LatestSourceValue::Failed(_),
                _,
            ) => Space::new().into(),
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, PowerMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |_row_state| true,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, PowerMessage>) -> Placed,
    ) -> Vec<Placed> {
        [
            shown(&self.power_profile.state).then(|| {
                placed(
                    &self.power_profile.state,
                    self.power_profile
                        .view(config, clock, place, &self.battery, &self.state)
                        .map(PowerMessage::PowerProfile),
                )
            }),
            shown(&self.battery_charge.state).then(|| {
                placed(
                    &self.battery_charge.state,
                    self.battery_charge
                        .view(config, clock, place, self.row_input(), &self.state)
                        .map(PowerMessage::BatteryCharge),
                )
            }),
            (self.presence_of_power_flow() == Presence::Listed && shown(&self.power_flow.state))
                .then(|| {
                    placed(
                        &self.power_flow.state,
                        self.power_flow
                            .view(config, clock, place, self.row_input(), &self.state)
                            .map(PowerMessage::PowerFlow),
                    )
                }),
            (BatteryTimeLeft::presence(
                &self.battery,
                &self.charge_curve,
                &self.power_profile.profile,
            ) == Presence::Listed
                && shown(&self.battery_time_left.state))
            .then(|| {
                placed(
                    &self.battery_time_left.state,
                    self.battery_time_left
                        .view(config, clock, place, self.row_input(), &self.state)
                        .map(PowerMessage::BatteryTimeLeft),
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PowerMessage> {
        NodeAction::Batch(vec![
            self.power_profile
                .update(
                    PowerProfileMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(PowerMessage::PowerProfile),
            self.battery_charge
                .update(message.clone(), config, clock, &self.state)
                .map(PowerMessage::BatteryCharge),
            self.power_flow
                .update(
                    PowerFlowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(PowerMessage::PowerFlow),
            self.battery_time_left
                .update(
                    BatteryTimeLeftMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(PowerMessage::BatteryTimeLeft),
        ])
    }

    #[must_use]
    pub fn presence_of_power_flow(&self) -> Presence {
        match self.battery.get() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }
}

impl PanelNode for PowerGroup {
    type Message = PowerMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, PowerMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, clock))
                    .value(self.headline_view(config, clock, placement))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            DrawPlacement::Handle(Engagement::default()),
                            (),
                            (),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |row_state| row_state.effective_pin(&self.state) == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => row![
                self.icon_view(config, clock),
                self.headline_view(config, clock, placement)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: PowerMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<PowerMessage> {
        match message {
            PowerMessage::Battery(delivery) => self.receive_battery(delivery, config, clock),
            PowerMessage::ChargeCurveLoaded(curve) => {
                self.charge_curve.loaded(curve);
                NodeAction::None
            }
            PowerMessage::PowerProfile(message) => self
                .power_profile
                .update(message, config, clock, &self.state)
                .map(PowerMessage::PowerProfile),
            PowerMessage::BatteryCharge(message) => self
                .battery_charge
                .update(message, config, clock, &self.state)
                .map(PowerMessage::BatteryCharge),
            PowerMessage::PowerFlow(message) => self
                .power_flow
                .update(message, config, clock, &self.state)
                .map(PowerMessage::PowerFlow),
            PowerMessage::BatteryTimeLeft(BatteryTimeLeftMessage::SwitchToProfile(profile)) => self
                .power_profile
                .update(
                    PowerProfileMessage::SwitchToProfile(profile),
                    config,
                    clock,
                    &self.state,
                )
                .map(PowerMessage::PowerProfile),
            PowerMessage::BatteryTimeLeft(message) => self
                .battery_time_left
                .update(message, config, clock, &self.state)
                .map(PowerMessage::BatteryTimeLeft),
            PowerMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            PowerMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<PowerMessage> {
        let estimate_readers_live = [
            self.power_flow.state.liveness(&self.state),
            self.battery_time_left.state.liveness(&self.state),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        let battery_readers_live = estimate_readers_live
            || [
                self.power_profile.state.liveness(&self.state),
                self.battery_charge.state.liveness(&self.state),
            ]
            .iter()
            .any(|liveness| *liveness != Liveness::Closed);
        let battery = if battery_readers_live {
            self.system_bus
                .subscription(|system_bus| source_subscription(BatterySource { system_bus }))
                .map(PowerMessage::Battery)
        } else {
            Subscription::none()
        };
        let profile_estimates = if estimate_readers_live {
            PowerProfile::status_feeds(&self.system_bus).map(PowerMessage::PowerProfile)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            battery,
            profile_estimates,
            self.power_profile
                .subscription(config, &self.state)
                .map(PowerMessage::PowerProfile),
            self.power_flow
                .subscription(config, &self.state)
                .map(PowerMessage::PowerFlow),
        ])
    }
}

impl PowerGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Power.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        match row {
            name if *name == self.power_profile.name() => {
                Some(
                    self.power_profile
                        .hover_card(config, clock, &self.battery, &self.state),
                )
            }
            name if *name == self.battery_charge.name() => {
                Some(
                    self.battery_charge
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.power_flow.name() => {
                Some(
                    self.power_flow
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.battery_time_left.name() => Some(
                self.battery_time_left
                    .hover_card(config, clock, self.row_input(), &self.state),
            ),
            _ => None,
        }
    }
}
