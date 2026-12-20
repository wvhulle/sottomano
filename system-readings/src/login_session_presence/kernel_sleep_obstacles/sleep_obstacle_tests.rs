use super::{
    ExternalPower, IdleActionSetting, KernelHibernation, LogindCapability, ResumeDevice,
    ShutdownSchedule, SleepObstacles, SleepState, SleepStateSupport,
};

fn obstacles_with(capabilities: [LogindCapability; 4]) -> SleepObstacles {
    SleepObstacles {
        sleep_states: [
            SleepState::Suspend,
            SleepState::Hibernate,
            SleepState::HybridSleep,
            SleepState::SuspendThenHibernate,
        ]
        .into_iter()
        .zip(capabilities)
        .map(|(state, capability)| SleepStateSupport { state, capability })
        .collect(),
        sleep_order: vec![
            SleepState::SuspendThenHibernate,
            SleepState::Suspend,
            SleepState::Hibernate,
        ],
        kernel_hibernation: KernelHibernation::Allowed,
        resume_device: ResumeDevice::Configured,
        blocking_inhibitors: Vec::new(),
        idle_action_setting: IdleActionSetting::Ignored,
        shutdown_schedule: ShutdownSchedule::NotScheduled,
        external_power: ExternalPower::Disconnected,
    }
}

#[test]
fn the_first_available_state_in_logind_order_is_what_runs() {
    let obstacles = obstacles_with([
        LogindCapability::Allowed,
        LogindCapability::Unsupported,
        LogindCapability::Unsupported,
        LogindCapability::Unsupported,
    ]);
    assert_eq!(obstacles.sleep_state_that_runs(), Some(SleepState::Suspend));
}
