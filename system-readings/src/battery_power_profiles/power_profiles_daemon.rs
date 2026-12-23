use std::{str::FromStr, time::Duration};

use futures::{Stream, StreamExt, TryFutureExt, stream};
use zbus::{proxy, proxy::CacheProperties};

use crate::{
    PolledSource, ReadCadence, Source,
    backing_service_availability::Availability,
    blocking_background_work::blocking_poll,
    cpu_memory_compute::cpu_core_loads,
    non_empty_text::non_empty,
    screen_brightness_color::clightd_backlight,
    source_loops::{ChangeTriggerStreams, poll_loop},
    system_protocol_clients::{
        dbus_desktop_buses::{BusReadError, Properties, SystemBus, name_owned, prop, text_prop},
        sysfs_attribute_reads,
    },
};

const CONDITIONS_POLLING: Duration = Duration::from_secs(5);

const DAEMON_SERVICE: &str = "net.hadess.PowerProfiles";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Profile {
    PowerSaver,
    Balanced,
    Performance,
}

impl Profile {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Profile::PowerSaver => "power-saver",
            Profile::Balanced => "balanced",
            Profile::Performance => "performance",
        }
    }

    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Profile::PowerSaver => "Power saver",
            Profile::Balanced => "Balanced",
            Profile::Performance => "Performance",
        }
    }

    #[must_use]
    pub fn scale(self) -> f64 {
        match self {
            Profile::PowerSaver => 0.6,
            Profile::Balanced => 1.0,
            Profile::Performance => 1.5,
        }
    }

    #[must_use]
    pub fn position(self) -> f32 {
        match self {
            Profile::PowerSaver => 0.0,
            Profile::Balanced => 50.0,
            Profile::Performance => 100.0,
        }
    }

    #[must_use]
    pub fn nearest_position_profile(position: f32) -> Self {
        #[allow(clippy::cast_possible_truncation)]
        match (position / 50.0).round() as i32 {
            step if step <= 0 => Profile::PowerSaver,
            1 => Profile::Balanced,
            _ => Profile::Performance,
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("power profile {profile_name:?} is unknown")]
pub struct UnknownProfile {
    pub profile_name: String,
}

impl FromStr for Profile {
    type Err = UnknownProfile;

    fn from_str(name: &str) -> Result<Self, UnknownProfile> {
        match name.trim() {
            "power-saver" => Ok(Profile::PowerSaver),
            "balanced" => Ok(Profile::Balanced),
            "performance" => Ok(Profile::Performance),
            _ => Err(UnknownProfile {
                profile_name: name.to_owned(),
            }),
        }
    }
}

#[proxy(
    interface = "net.hadess.PowerProfiles",
    default_service = "net.hadess.PowerProfiles",
    default_path = "/net/hadess/PowerProfiles"
)]
pub trait PowerProfiles {
    #[zbus(property)]
    fn active_profile(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn set_active_profile(&self, value: &str) -> zbus::Result<()>;
    #[zbus(property)]
    fn profiles(&self) -> zbus::Result<Vec<Properties>>;
    #[zbus(property)]
    fn active_profile_holds(&self) -> zbus::Result<Vec<Properties>>;
    #[zbus(property)]
    fn performance_degraded(&self) -> zbus::Result<String>;
}

pub async fn system_power_profiles(
    system_bus: &SystemBus,
) -> zbus::Result<PowerProfilesProxy<'static>> {
    PowerProfilesProxy::builder(&system_bus.connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Conditions {
    pub brightness_frac: f64,
    pub cpu_busy_frac: f64,
}

impl Conditions {
    #[must_use]
    pub fn new(brightness_frac: f64, cpu_busy_frac: f64) -> Self {
        Conditions {
            brightness_frac,
            cpu_busy_frac,
        }
    }

    #[must_use]
    pub fn current() -> Self {
        Conditions::new(
            clightd_backlight::internal_brightness_frac().unwrap_or(0.0),
            cpu_core_loads::cpu_busy_frac().unwrap_or(0.0),
        )
    }
}

#[derive(Debug, Clone, Hash)]
pub struct ConditionsSource {
    pub system_bus: SystemBus,
}

impl Source for ConditionsSource {
    type Value = Conditions;
    type SourceError = sysfs_attribute_reads::FileReadError;

    const NAME: &'static str = "Power conditions";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let system_bus = self.system_bus.clone();
        name_owned(system_bus.connection.clone(), DAEMON_SERVICE).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => {
                    Err(sysfs_attribute_reads::FileReadError::Missing(
                        "power-profiles-daemon",
                    ))
                }
                .map(|_: Conditions| ()),
            }
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for ConditionsSource {
    const POLL_PERIOD: Duration = CONDITIONS_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<Conditions, Self::SourceError> {
        let system_bus = self.system_bus.clone();
        let _buses = system_bus.clone();
        blocking_poll(move || Ok(Conditions::current())).await
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileHold {
    pub application_id: String,
    pub profile: Profile,
    pub reason: String,
}

#[derive(Debug)]
pub struct IncompleteProfileHold;

impl TryFrom<&Properties> for ProfileHold {
    type Error = IncompleteProfileHold;

    fn try_from(properties: &Properties) -> Result<Self, IncompleteProfileHold> {
        let decoded_hold = || {
            Some(ProfileHold {
                application_id: text_prop(properties, "ApplicationId")?,
                profile: text_prop(properties, "Profile")?
                    .parse()
                    .inspect_err(|unknown_profile: &UnknownProfile| {
                        tracing::warn!(
                            ?unknown_profile,
                            "power profile hold names an unknown profile"
                        );
                    })
                    .ok()?,
                reason: prop(properties, "Reason")?,
            })
        };
        decoded_hold().ok_or(IncompleteProfileHold)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PerformanceDegradation {
    Degraded { reason: String },
    FullPerformance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileStatus {
    pub active: Profile,
    pub offered: Vec<Profile>,
    pub holds: Vec<ProfileHold>,
    pub degraded: PerformanceDegradation,
}

#[derive(Debug, Clone, Hash)]
pub struct ProfileStatusSource {
    pub system_bus: SystemBus,
}

impl Source for ProfileStatusSource {
    type Value = ProfileStatus;
    type SourceError = BusReadError;

    const NAME: &'static str = "Power profile";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let system_bus = self.system_bus.clone();
        let system = system_bus.connection;
        name_owned(system.clone(), DAEMON_SERVICE).map(|availability| match availability {
            Availability::Available => Ok(()),
            Availability::Unavailable => Err(BusReadError::Absent),
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<ProfileStatus, Self::SourceError>> + Send + 'static {
        let system_bus = self.system_bus;
        let system = system_bus.connection;
        let system = system.clone();
        status_changes(system)
            .try_flatten_stream()
            .map(|status| status)
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

pub fn active_profile_changes(
    system: zbus::Connection,
) -> impl Stream<Item = zbus::Result<()>> + Send {
    async move {
        let daemon = PowerProfilesProxy::new(&system).await?;
        let profile_changes = daemon.receive_active_profile_changed().await;
        Ok::<_, zbus::Error>(profile_changes.map(|_| Ok(())))
    }
    .try_flatten_stream()
}

async fn status_changes(
    system: zbus::Connection,
) -> Result<impl Stream<Item = Result<ProfileStatus, BusReadError>>, BusReadError> {
    let daemon = PowerProfilesProxy::new(&system).await?;
    let changes = stream::select_all([
        daemon
            .receive_active_profile_changed()
            .await
            .map(drop)
            .boxed(),
        daemon.receive_profiles_changed().await.map(drop).boxed(),
        daemon
            .receive_active_profile_holds_changed()
            .await
            .map(drop)
            .boxed(),
        daemon
            .receive_performance_degraded_changed()
            .await
            .map(drop)
            .boxed(),
    ])
    .map(Ok::<_, BusReadError>);
    Ok(changes.triggered_rereads(move || {
        let daemon = daemon.clone();
        async move { read_status(&daemon).await }
    }))
}

fn known_profile(profile_name: &str) -> Result<Profile, BusReadError> {
    profile_name
        .parse::<Profile>()
        .map_err(|UnknownProfile { profile_name }| {
            BusReadError::UnexpectedReply(format!("unknown power profile {profile_name:?}"))
        })
}

fn offered_profile(properties: &Properties) -> Result<Profile, BusReadError> {
    let Some(profile_name) = text_prop(properties, "Profile") else {
        return Err(BusReadError::UnexpectedReply(
            "offered power profile has no name".to_owned(),
        ));
    };
    known_profile(&profile_name)
}

async fn read_status(daemon: &PowerProfilesProxy<'_>) -> Result<ProfileStatus, BusReadError> {
    let active = known_profile(&daemon.active_profile().await?)?;
    let offered = daemon
        .profiles()
        .await?
        .iter()
        .map(offered_profile)
        .collect::<Result<_, _>>()?;
    let holds = daemon.active_profile_holds().await?;
    let degraded = daemon.performance_degraded().await?;
    Ok(ProfileStatus {
        active,
        offered,
        holds: holds
            .iter()
            .filter_map(|properties| {
                ProfileHold::try_from(properties)
                    .inspect_err(|incomplete_hold| {
                        tracing::warn!(?incomplete_hold, "power profile hold is incomplete");
                    })
                    .ok()
            })
            .collect(),
        degraded: non_empty(degraded).map_or(PerformanceDegradation::FullPerformance, |reason| {
            PerformanceDegradation::Degraded { reason }
        }),
    })
}
