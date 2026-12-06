use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};

use self::{
    battery_charge_row::BatteryChargeRow, battery_time_indicator::battery_time_row::BatteryTimeRow,
    power_draw_row::PowerDrawRow, power_profile_row::PowerProfileRow,
};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    group_menus::group_menu_state::GroupMenuState,
};
mod battery_charge_row;
mod battery_time_indicator;
mod charger_connection;
mod charger_notices;
mod estimate_columns;
mod power_draw_row;
mod power_profile_row;
mod sample_spacing;

use battery_charge_row::{BATTERY_CHARGE_GLYPH, battery_indicator};
use battery_time_indicator::BatteryTimeIndicator;
use charger_connection::ChargerConnection;
use charger_notices::charger_notices;
use iced::{Subscription, Task};
use power_profile_row::power_profile_control::{
    PowerProfileControl, PowerProfileInteraction, PowerProfileMessage,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, own_bus_snapshot_subscription, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    battery_power_profiles::{
        battery_time_forecast::ChargeCurve,
        cpu_tuning_platform_profile::CpuTuning,
        upower_battery_state::{Battery, ChargerSupply},
    },
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::{Config, event_sounds::PowerSounds};

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator, group_notices::GroupUpdate,
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerRefreshedSource {
    Battery,
    Profile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerBusRequest {
    Refresh(PowerRefreshedSource),
}

#[derive(Default)]
pub struct PowerGroup {
    battery: SubscribedSnapshot<Battery>,
    time_indicator: BatteryTimeIndicator,
    power_profile: PowerProfileControl,
    charger: SubscribedSnapshot<ChargerSupply>,
    cpu_tuning: SubscribedSnapshot<CpuTuning>,
}

#[derive(Debug)]
pub enum PowerMessage {
    Battery(SnapshotDelivery<Battery>),
    ChargerFetched(SnapshotDelivery<ChargerSupply>),
    CpuTuningFetched(SnapshotDelivery<CpuTuning>),
    ChargeCurveLoaded(Box<ChargeCurve>),
    PowerProfile(PowerProfileMessage),
}

#[derive(Debug, Clone)]
pub enum PowerInteraction {
    PowerProfile(PowerProfileInteraction),
    OnBuses(PowerBusRequest),
}

fn cpu_tuning_card_sources(_: &Config) -> Subscription<PanelMenusMessage> {
    own_bus_snapshot_subscription::<CpuTuning, ()>((), |buses, ()| buses)
        .map(PowerMessage::CpuTuningFetched)
        .map(PanelMenusMessage::from)
}

fn charger_card_sources(_: &Config) -> Subscription<PanelMenusMessage> {
    snapshot_subscription::<ChargerSupply>(())
        .map(PowerMessage::ChargerFetched)
        .map(PanelMenusMessage::from)
}

impl PowerGroup {
    pub fn group_collapsed(&mut self) {
        self.power_profile.close();
    }

    pub fn subscription(buses: &DesktopBuses) -> Subscription<PowerMessage> {
        Subscription::batch([
            PowerProfileControl::subscription(buses).map(PowerMessage::PowerProfile),
            snapshot_subscription::<Battery>(buses.clone()).map(PowerMessage::Battery),
        ])
    }

    pub fn on_buses(
        &mut self,
        request: PowerBusRequest,
        buses: &DesktopBuses,
    ) -> Task<PowerMessage> {
        match request {
            PowerBusRequest::Refresh(PowerRefreshedSource::Battery) => {
                first_delivery::<Battery>(buses.clone()).map(PowerMessage::Battery)
            }
            PowerBusRequest::Refresh(PowerRefreshedSource::Profile) => {
                PowerProfileControl::refresh(buses).map(PowerMessage::PowerProfile)
            }
        }
    }

    pub fn update(
        &mut self,
        power_message: PowerMessage,
        clock: Clock,
        sounds: &PowerSounds,
    ) -> GroupUpdate<PowerMessage> {
        let task = match power_message {
            PowerMessage::Battery(sample) => return self.receive_battery(sample, clock, sounds),
            PowerMessage::ChargerFetched(fetched) => {
                self.charger.receive(fetched, clock);
                Task::none()
            }
            PowerMessage::CpuTuningFetched(fetched) => {
                self.cpu_tuning.receive(fetched, clock);
                Task::none()
            }
            PowerMessage::ChargeCurveLoaded(curve) => {
                self.time_indicator.loaded(curve);
                Task::none()
            }
            PowerMessage::PowerProfile(profile_message) => self
                .power_profile
                .update(profile_message, clock)
                .map(PowerMessage::PowerProfile),
        };
        GroupUpdate::from(task)
    }

    fn receive_battery(
        &mut self,
        sample: SnapshotDelivery<Battery>,
        clock: Clock,
        sounds: &PowerSounds,
    ) -> GroupUpdate<PowerMessage> {
        let previous_connection = self.battery.get().map(ChargerConnection::from);
        self.battery.receive(sample, clock);
        let observed = GroupUpdate::from(self.observe_battery(clock));
        let Some(previous) = previous_connection else {
            return observed;
        };
        let Some(current) = self.battery.get().map(ChargerConnection::from) else {
            return observed;
        };
        observed.with_notices(charger_notices(previous, current, sounds))
    }

    pub fn interact(&mut self, interaction: PowerInteraction) -> Task<PowerMessage> {
        match interaction {
            PowerInteraction::PowerProfile(profile_interaction) => self
                .power_profile
                .interact(profile_interaction)
                .map(PowerMessage::PowerProfile),
            PowerInteraction::OnBuses(_) => Task::none(),
        }
    }

    fn observe_battery(&mut self, clock: Clock) -> Task<PowerMessage> {
        let now = clock.instant;
        let Some(battery) = self.battery.get() else {
            return Task::none();
        };
        Task::batch([
            self.time_indicator
                .learn(battery, now)
                .map(PowerMessage::ChargeCurveLoaded),
            self.power_profile
                .observe_battery(battery, now)
                .map(PowerMessage::PowerProfile),
        ])
    }

    #[must_use]
    fn headline_indicator<'view>(&'view self, config: &'view Config) -> GroupIndicator<'view> {
        match &self.battery {
            SubscribedSnapshot::Available { .. } => self
                .battery
                .indicator(battery_indicator, BATTERY_CHARGE_GLYPH.into()),
            SubscribedSnapshot::Unavailable { .. } => match &self.power_profile.status {
                SubscribedSnapshot::Available { .. } => self
                    .power_profile
                    .control
                    .indicator(config.calendar.locale)
                    .with_headline_glyph(Phosphor::Plug(Weight::Regular).into()),
                SubscribedSnapshot::Unavailable { cause } => {
                    cause.indicator(Phosphor::Plug(Weight::Regular).into())
                }
            },
        }
    }
}

fn battery_refresh() -> PowerInteraction {
    PowerInteraction::OnBuses(PowerBusRequest::Refresh(PowerRefreshedSource::Battery))
}

#[derive(Clone, Copy)]
pub struct PowerGroupNode<'model> {
    pub power: &'model PowerGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> PowerGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Power)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::Power.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::Power,
            self.power.headline_indicator(self.config),
        )
    }
}

impl<'model> PanelNode<'model> for PowerGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, _clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let power = self.power;
        let config = self.config;
        let locale = config.calendar.locale;
        power
            .power_profile_rows(config)
            .into_iter()
            .map(|indicator| Box::new(PowerProfileRow { group, indicator }) as BoxedNode<'model>)
            .chain(power.battery_charge_rows().into_iter().map(|indicator| {
                Box::new(BatteryChargeRow { group, indicator }) as BoxedNode<'model>
            }))
            .chain(
                power.power_draw_rows(locale).into_iter().map(|indicator| {
                    Box::new(PowerDrawRow { group, indicator }) as BoxedNode<'model>
                }),
            )
            .chain(
                power
                    .battery_time_rows(locale, &config.panel_menus.hardware.power.sounds)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(BatteryTimeRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
