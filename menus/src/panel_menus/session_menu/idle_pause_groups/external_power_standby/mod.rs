use iced::Task;
use sottomano_surfaces::{
    background_runtime::{
        background_work::logged_failure_task,
        sqlite_singleton_flag,
        sqlite_singleton_flag::{SingletonFlag, SingletonFlagState},
    },
    glyph_icons::phosphor::{Phosphor, Weight},
};
use sottomano_system_readings::login_session_presence::kernel_sleep_obstacles::ExternalPower;

use super::{IdlePauseGroups, IdlePauseInteraction, IdlePauseMessage, StandbyArming};
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    toggle_control::{IconToggle, SwitchPosition, SwitchPresses},
};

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

impl IdlePauseGroups {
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

    pub(super) fn external_power_standby_row<'view>(&self) -> GroupIndicator<'view> {
        GroupIndicator::toggle(
            IconToggle::new(
                "Standby on mains",
                Phosphor::Plug(Weight::Regular),
                self.external_power_standby,
                SwitchPresses {
                    turning_on: "let idle standby run on external power",
                    turning_off: "skip idle standby while on external power",
                },
            ),
            IdlePauseInteraction::ToggleExternalPowerStandby,
        )
    }
}

#[cfg(test)]
mod tests {
    use sottomano_surfaces::background_runtime::sqlite_singleton_flag::read_flag;
    use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

    use super::ExternalPowerStandby;

    #[test]
    fn a_fresh_store_skips_standby_on_external_power() {
        assert_eq!(
            ExternalPowerStandby::Skipped,
            read_flag(&mut migrated_in_memory_store()).unwrap()
        );
    }
}
