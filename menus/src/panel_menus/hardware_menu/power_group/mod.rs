use sottomano_surfaces::indicator_group_identity::{IndicatorGroupIdentity, NodeName};

use self::{
    battery_charge::BatteryCharge, battery_time::battery_time_left::BatteryTimeLeft,
    power_flow::PowerFlow, power_profile::PowerProfile,
};
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{DynIndicator, ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
};

mod battery_charge;
mod battery_time;
mod charger_connection;
mod charger_notices;
mod estimate_columns;
mod power_flow;
mod power_profile;
mod sample_spacing;

use battery_time::BatteryTimeIndicator;
use charger_connection::ChargerConnection;
use charger_notices::charger_notices;
use iced::{Subscription, Task};
use power_profile::power_profile_control::{
    PowerProfileControl, PowerProfileInteraction, PowerProfileMessage,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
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

use crate::group_indicators::{
    group_notices::GroupUpdate, subscribed_snapshot::SubscribedSnapshot,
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
}

pub(super) fn battery_refresh() -> PowerInteraction {
    PowerInteraction::OnBuses(PowerBusRequest::Refresh(PowerRefreshedSource::Battery))
}

impl<'model> PanelNode<'model> for &'model PowerGroup {
    type Message = PowerMessage;
    type Interaction = PowerInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Power.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        match self.battery {
            SubscribedSnapshot::Available { .. } => NodeIcon::Absent,
            SubscribedSnapshot::Unavailable { .. } => {
                NodeIcon::Glyph(Phosphor::Plug(Weight::Regular).into())
            }
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let power = *self;
        vec![
            ErasedIndicator(PowerProfile { power }).into(),
            ErasedIndicator(BatteryCharge { power }).into(),
            ErasedIndicator(PowerFlow { power }).into(),
            ErasedIndicator(BatteryTimeLeft { power }).into(),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for &'model PowerGroup {
    type Headline = Box<dyn DynIndicator<'model> + 'model>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Power)
    }

    fn headline(&self) -> Box<dyn DynIndicator<'model> + 'model> {
        let power = *self;
        match power.battery {
            SubscribedSnapshot::Available { .. } => ErasedIndicator(BatteryCharge { power }).into(),
            SubscribedSnapshot::Unavailable { .. } => {
                ErasedIndicator(PowerProfile { power }).into()
            }
        }
    }
}
