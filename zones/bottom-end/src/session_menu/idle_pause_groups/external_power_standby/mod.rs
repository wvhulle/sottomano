use iced::Task;
use sottomano_panel_nodes::{
    group_indicators::toggle_control::{SwitchPosition, SwitchPresses},
    idle_chain::relative_idle_chain::StandbyArming,
    setting_indicators::setting_switch::{SettingSwitch, SwitchReading},
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::logged_failure_task,
        sqlite_singleton_flag,
        sqlite_singleton_flag::{SingletonFlag, SingletonFlagState},
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_keys::idle_pause_indicators::IdlePauseIndicatorKey,
};
use sottomano_system_readings::login_session_presence::kernel_sleep_obstacles::ExternalPower;

use super::{IdleChainState, IdlePauseGroups, IdlePauseMessage};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalPowerStandby {
    Permitted,
    Skipped,
}

impl SingletonFlagState for ExternalPowerStandby {
    const STORED_FLAG: SingletonFlag = SingletonFlag::StandbyOnExternalPower;
    const STORED_AS_SET: Self = ExternalPowerStandby::Permitted;
    const STORED_AS_CLEARED: Self = ExternalPowerStandby::Skipped;
}

impl ExternalPowerStandby {
    const fn toggled(self) -> Self {
        match self {
            ExternalPowerStandby::Permitted => ExternalPowerStandby::Skipped,
            ExternalPowerStandby::Skipped => ExternalPowerStandby::Permitted,
        }
    }
}

impl From<ExternalPowerStandby> for SwitchPosition {
    fn from(external_power_standby: ExternalPowerStandby) -> Self {
        match external_power_standby {
            ExternalPowerStandby::Permitted => SwitchPosition::On,
            ExternalPowerStandby::Skipped => SwitchPosition::Off,
        }
    }
}

impl IdleChainState {
    pub(super) fn standby_arming(&self) -> StandbyArming {
        let Some(obstacles) = self.sleep_obstacles.get() else {
            return StandbyArming::Armed;
        };
        match (self.external_power_standby, obstacles.external_power) {
            (ExternalPowerStandby::Skipped, ExternalPower::Connected) => {
                StandbyArming::SkippedOnExternalPower
            }
            (ExternalPowerStandby::Permitted, _) | (_, ExternalPower::Disconnected) => {
                StandbyArming::Armed
            }
        }
    }

    pub(super) fn toggle_external_power_standby(&mut self) -> Task<IdlePauseMessage> {
        self.external_power_standby = self.external_power_standby.toggled();
        let persist = logged_failure_task(
            "standby on external power: save".to_owned(),
            sqlite_singleton_flag::save(self.external_power_standby),
        );
        Task::batch([persist, self.rearm()])
    }
}

pub(super) fn standby_on_mains_switch() -> SettingSwitch<IdlePauseGroups> {
    SettingSwitch::new(
        IdlePauseIndicatorKey::StandbyOnMains.title(),
        |_position| Phosphor::Plug(Weight::Regular),
        SwitchPresses {
            turning_on: "let idle standby run on external power",
            turning_off: "skip idle standby while on external power",
        },
        |input| SwitchReading::from(SwitchPosition::from(input.external_power_standby)),
    )
}
