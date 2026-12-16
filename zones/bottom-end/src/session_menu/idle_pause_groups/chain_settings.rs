use iced::Task;
use sottomano_panel_nodes::{
    group_indicators::node_tree::BusLink,
    idle_chain::{
        idle_notify_ladder::timer::{ActionAvailability, IdleTimer},
        relative_idle_chain::{
            HibernateDelayDemand, ResolvedIdleChain, StageSetting, SuspendThenHibernateSupport,
        },
    },
    menu_update::ScreenOffOverride,
};
use sottomano_system_commands::login_session_presence::hibernate_delay_writes::apply_hibernate_delay;
use sottomano_system_readings::{
    login_session_presence::{
        idle_session_actions::IdleAction,
        kernel_sleep_obstacles::{LogindCapability, SleepState},
        system_hibernate_delay::HibernateDelay,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};

use super::{IdleChainState, IdlePauseMessage};
use crate::session_menu::idle_pause_groups::HibernateDelayApply;

pub(super) fn capability_availability(capability: Option<LogindCapability>) -> ActionAvailability {
    match capability {
        Some(LogindCapability::NotPermitted | LogindCapability::Unsupported) => {
            ActionAvailability::Unavailable
        }
        Some(LogindCapability::Allowed | LogindCapability::AfterAuthorisation) | None => {
            ActionAvailability::Available
        }
    }
}

impl IdleChainState {
    pub(super) fn apply_wanted_hibernate_delay(
        &mut self,
        system_bus: &BusLink<SystemBus>,
    ) -> Task<IdlePauseMessage> {
        let BusLink::Connected(system_bus) = system_bus else {
            return Task::none();
        };
        let HibernateDelayDemand::Wanted(wanted_delay) = self.idle_chain().hibernate_delay_demand()
        else {
            return Task::none();
        };
        if self.hibernate_delay.get() == Some(&HibernateDelay::Configured(wanted_delay)) {
            self.hibernate_delay_apply = HibernateDelayApply::Settled;
            return Task::none();
        }
        self.hibernate_delay_apply = HibernateDelayApply::Applying;
        Task::perform(
            apply_hibernate_delay(system_bus.clone(), wanted_delay),
            IdlePauseMessage::HibernateDelayApplied,
        )
    }

    fn suspend_then_hibernate_support(&self) -> SuspendThenHibernateSupport {
        let capability = self
            .sleep_obstacles
            .get()
            .map(|obstacles| obstacles.sleep_state_capability(SleepState::SuspendThenHibernate));
        match capability_availability(capability) {
            ActionAvailability::Available => SuspendThenHibernateSupport::Permitted,
            ActionAvailability::Unavailable => SuspendThenHibernateSupport::Refused,
        }
    }

    pub(super) fn resolved_chain_with(
        &self,
        setting_of: impl Fn(&IdleTimer) -> StageSetting,
    ) -> ResolvedIdleChain {
        let settings = IdleAction::ALL.map(|stage| {
            let stage_setting = setting_of(&self.pause(stage).timer);
            let ScreenOffOverride::QuietHours(quiet_offset) = self.screen_off_override else {
                return stage_setting;
            };
            match (stage, stage_setting) {
                (IdleAction::ScreenOff, StageSetting::After(_) | StageSetting::Off) => {
                    StageSetting::After(quiet_offset)
                }
                _ => stage_setting,
            }
        });
        ResolvedIdleChain::resolve(
            settings,
            self.suspend_then_hibernate_support(),
            self.standby_arming(),
        )
    }

    #[must_use]
    pub fn idle_chain(&self) -> ResolvedIdleChain {
        self.resolved_chain_with(IdleTimer::setting)
    }
}
