use std::{collections::HashMap, iter::once, ops::RangeInclusive, sync::Arc, time::Instant};

use iced::Task;
use sottomano_panel_nodes::group_indicators::{
    node_tree::BusLink,
    slider_control::{Action, ControlMessage, SliderControl},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, headed_table},
        keyed_record_table::TableRecord,
        latest_source_value::{LatestSourceValue, combined_section},
        value_cells::LabeledValue,
    },
};
use sottomano_system_commands::battery_power_profiles::power_profile_selection;
use sottomano_system_readings::{
    Source,
    battery_power_profiles::{
        battery_time_forecast::{
            Estimate, RegressionState, load_power_regressions, save_power_regression,
            time_until_empty,
        },
        power_profiles_daemon::{
            Conditions, ConditionsSource, Profile, ProfileStatus, ProfileStatusSource,
        },
        upower_battery_state::{Battery, BatterySource, ChargeStatus},
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use uom::si::{f64::Power, power::watt};

use crate::hardware_menu::power_group::{
    estimate_columns::{ESTIMATE_HEADINGS, Forecast, Unforecastable},
    power_flow::LaptopDrawEstimate,
    power_profile::profile_status_sections::profile_status_section,
    sample_spacing::SampleSpacing,
};

const RANGE: RangeInclusive<f32> = 0.0..=100.0;
const STEP: f32 = 50.0;

fn profile_face(profile: Profile) -> Phosphor {
    match profile {
        Profile::PowerSaver => Phosphor::Leaf(Weight::Regular),
        Profile::Balanced => Phosphor::Scales(Weight::Regular),
        Profile::Performance => Phosphor::Rocket(Weight::Regular),
    }
}
const MIN_SAMPLE_W: f64 = 0.5;

pub struct PowerProfileControl {
    pub control: SliderControl,
    pub status: LatestSourceValue<ProfileStatusSource>,
    conditions: LatestSourceValue<ConditionsSource>,
    profile_models: DrainModelLearning,
}

enum DrainModelLearning {
    NotLoaded,
    Loading,
    Learning {
        models: HashMap<Profile, RegressionState>,
        spacing: SampleSpacing,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProfileActivity {
    Active,
    Inactive,
}

impl Default for PowerProfileControl {
    fn default() -> Self {
        Self {
            control: SliderControl::new("Power profile", RANGE, profile_face(Profile::Balanced))
                .slider_step(STEP)
                .scroll_step(STEP)
                .icon_only()
                .readout(|value, _| Profile::nearest_position_profile(value).title().to_string())
                .glyph(|value, _| profile_face(Profile::nearest_position_profile(value))),
            status: LatestSourceValue::default(),
            conditions: LatestSourceValue::default(),
            profile_models: DrainModelLearning::NotLoaded,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ProfileControlMessage {
    Status(Result<Arc<ProfileStatus>, <ProfileStatusSource as Source>::SourceError>),
    Conditions(Result<Arc<Conditions>, <ConditionsSource as Source>::SourceError>),
    Loaded(HashMap<Profile, RegressionState>),
    ControlCommitted(ControlMessage),
}

pub fn commit_profile_switch(
    system_bus: &BusLink<SystemBus>,
    profile: Profile,
) -> Task<ProfileControlMessage> {
    let BusLink::Connected(system_bus) = system_bus else {
        return Task::none();
    };
    ControlMessage::commit(
        "power profile set",
        profile.position(),
        power_profile_selection::set(system_bus.clone(), profile),
    )
    .map(ProfileControlMessage::ControlCommitted)
}

struct DrainSample {
    profile: Profile,
    conditions: Conditions,
    draw: Power,
}

impl PowerProfileControl {
    pub fn close(&mut self) {
        self.control.close();
    }

    pub fn update(
        &mut self,
        system_bus: &BusLink<SystemBus>,
        profile_message: ProfileControlMessage,
        clock: Clock,
    ) -> Task<ProfileControlMessage> {
        match profile_message {
            ProfileControlMessage::Status(delivery) => {
                self.status.receive_pushed(delivery);
                if let Some(profile) = self.active_profile() {
                    self.control
                        .update(ControlMessage::Sample(profile.position()));
                }
            }
            ProfileControlMessage::Conditions(delivery) => {
                self.conditions.receive_polled(delivery, clock);
            }
            ProfileControlMessage::Loaded(models) => {
                self.profile_models = DrainModelLearning::Learning {
                    models,
                    spacing: SampleSpacing::Interrupted,
                };
            }
            ProfileControlMessage::ControlCommitted(control_message) => {
                return self.update_control(system_bus, control_message);
            }
        }
        Task::none()
    }

    pub fn update_control(
        &mut self,
        system_bus: &BusLink<SystemBus>,
        control_message: ControlMessage,
    ) -> Task<ProfileControlMessage> {
        match self.control.update(control_message) {
            Action::Commit(value) => {
                commit_profile_switch(system_bus, Profile::nearest_position_profile(value))
            }
            Action::Opened | Action::None | Action::Right | Action::Adjust(_) => Task::none(),
        }
    }

    fn active_profile(&self) -> Option<Profile> {
        self.status.get().map(|status| status.active)
    }

    pub fn profiles_saving_more_power(&self) -> impl Iterator<Item = Profile> {
        self.status.get().into_iter().flat_map(|status| {
            status
                .offered
                .iter()
                .copied()
                .filter(|profile| profile.scale() < status.active.scale())
        })
    }

    fn drain_sample(&self, battery: &Battery) -> Option<DrainSample> {
        let measurable = battery.status == ChargeStatus::Discharging
            && battery.power > Power::new::<watt>(MIN_SAMPLE_W);
        let &conditions = self.conditions.get()?;
        Some(DrainSample {
            profile: self.active_profile()?,
            conditions,
            draw: measurable.then_some(battery.power)?,
        })
    }

    pub fn observe_battery(
        &mut self,
        battery: &Battery,
        now: Instant,
    ) -> Task<ProfileControlMessage> {
        let sample = self.drain_sample(battery);
        let DrainModelLearning::Learning { models, spacing } = &mut self.profile_models else {
            return self.start_loading(&battery.serial);
        };
        let Some(sample) = sample else {
            *spacing = SampleSpacing::Interrupted;
            return Task::none();
        };
        let since_previous = spacing.sampled_now(now);
        let next = models
            .remove(&sample.profile)
            .unwrap_or_else(|| RegressionState::seed(sample.draw))
            .observe(sample.conditions, sample.draw, since_previous);
        models.insert(sample.profile, next);
        Task::future(save_power_regression(
            battery.serial.clone(),
            sample.profile,
            next,
        ))
        .discard()
    }

    fn start_loading(&mut self, serial: &str) -> Task<ProfileControlMessage> {
        if matches!(self.profile_models, DrainModelLearning::Loading) || serial.is_empty() {
            return Task::none();
        }
        self.profile_models = DrainModelLearning::Loading;
        Task::future(load_power_regressions(serial.to_string())).map(ProfileControlMessage::Loaded)
    }

    fn drain_estimates(
        &self,
        battery: &LatestSourceValue<BatterySource>,
    ) -> Option<HashMap<Profile, Option<Estimate>>> {
        let battery = battery.get()?;
        let &conditions = self.conditions.get()?;
        let DrainModelLearning::Learning { models, .. } = &self.profile_models else {
            return None;
        };
        if battery.status != ChargeStatus::Discharging {
            return None;
        }
        let status = self.status.get()?;
        Some(time_until_empty(
            battery,
            &status.offered,
            status.active,
            conditions,
            models,
        ))
    }

    pub fn expected_draw(&self) -> LaptopDrawEstimate {
        let DrainModelLearning::Learning { models, .. } = &self.profile_models else {
            return LaptopDrawEstimate::NotModelled;
        };
        let Some(&conditions) = self.conditions.get() else {
            return LaptopDrawEstimate::NotModelled;
        };
        let Some(model) = self
            .active_profile()
            .and_then(|active_profile| models.get(&active_profile))
        else {
            return LaptopDrawEstimate::NotModelled;
        };
        let expected_draw = model.expected_draw(conditions);
        if expected_draw > Power::default() {
            LaptopDrawEstimate::Modelled(expected_draw)
        } else {
            LaptopDrawEstimate::NotModelled
        }
    }

    pub fn active_estimate(&self, battery: &LatestSourceValue<BatterySource>) -> Option<Estimate> {
        self.drain_estimates(battery)?
            .get(&self.active_profile()?)
            .copied()
            .flatten()
    }

    pub fn sections(&self, battery: &LatestSourceValue<BatterySource>) -> Vec<Section> {
        let active = LabeledValue::new("Active", self.control.readout_cell());
        let battery_life = self.drain_estimates(battery).map(|estimates| {
            combined_section(
                "Battery life",
                battery,
                &self.conditions,
                |_battery, _conditions| self.battery_life_section(&estimates),
            )
        });
        once(
            self.status
                .section(|profile_status| profile_status_section(profile_status, active)),
        )
        .chain(battery_life)
        .collect()
    }

    fn battery_life_section(&self, estimates: &HashMap<Profile, Option<Estimate>>) -> SectionBody {
        let active_profile = Profile::nearest_position_profile(
            self.control.expanding_slider.synced_value.shown_value(),
        );
        let offered_profiles = self
            .status
            .get()
            .into_iter()
            .flat_map(|status| status.offered.iter().copied());
        let lives = offered_profiles.map(|profile| ProfileLife {
            profile,
            activity: if profile == active_profile {
                ProfileActivity::Active
            } else {
                ProfileActivity::Inactive
            },
            forecast: estimates.get(&profile).copied().flatten().map_or(
                Forecast::Unavailable(Unforecastable::NoDrainHistory),
                Forecast::Estimated,
            ),
        });
        SectionBody {
            caption: Caption::Captioned(
                "Time until empty if you switch to each profile now.".into(),
            ),
            content: SectionContent::Table(headed_table(ESTIMATE_HEADINGS, lives)),
        }
    }
}

struct ProfileLife {
    profile: Profile,
    activity: ProfileActivity,
    forecast: Forecast,
}

impl ProfileLife {
    fn title(&self) -> String {
        match self.activity {
            ProfileActivity::Active => format!("{} (active)", self.profile.title()),
            ProfileActivity::Inactive => self.profile.title().to_string(),
        }
    }
}

impl From<ProfileLife> for TableRecord<3> {
    fn from(profile_life: ProfileLife) -> Self {
        TableRecord::with_cells(profile_life.title(), profile_life.forecast.cells())
    }
}
