use std::time::Duration;

use sottomano_bottom_end_zone::{
    BottomEndMessage,
    session_menu::{
        idle_pause_groups::{IdlePauseMessage, Timeouts},
        menu_routing::SessionMenuMessage,
    },
};
use sottomano_panel_menus::{
    panel_bars::bottom_bar::BottomBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::BottomEndMenuKey},
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::login_session_presence::{
    idle_session_actions::IdleAction,
    kernel_sleep_obstacles::{
        ExternalPower, IdleActionSetting, KernelHibernation, LogindCapability, ResumeDevice,
        SecretMemoryHolder, ShutdownSchedule, SleepObstacles, SleepState, SleepStateSupport,
        WindowOwnership,
    },
};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: MenuPath::from(BottomEndMenuKey::Session),
        position: Position::Bottom,
        families: vec![IndicatorGroupFamily::IdleTimeouts],
        messages: [
            IdlePauseMessage::Loaded(Timeouts::from_iter([
                (IdleAction::Lock, Duration::from_mins(15)),
                (IdleAction::ScreenOff, Duration::from_mins(5)),
                (IdleAction::Sleep, Duration::from_mins(40)),
            ])),
            IdlePauseMessage::SleepObstacles(Box::new(Ok(hibernation_held_by_secret_memory()))),
        ]
        .into_iter()
        .map(|message| {
            PanelMenusMessage::Bottom(BottomBarMessage::End(BottomEndMessage::Session(
                SessionMenuMessage::IdlePause(message),
            )))
        })
        .collect(),
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}

fn hibernation_held_by_secret_memory() -> SleepObstacles {
    SleepObstacles {
        sleep_states: [
            SleepState::Suspend,
            SleepState::Hibernate,
            SleepState::HybridSleep,
            SleepState::SuspendThenHibernate,
        ]
        .map(|state| SleepStateSupport {
            state,
            capability: if state == SleepState::Suspend {
                LogindCapability::Allowed
            } else {
                LogindCapability::Unsupported
            },
        })
        .to_vec(),
        sleep_order: vec![
            SleepState::SuspendThenHibernate,
            SleepState::Suspend,
            SleepState::Hibernate,
        ],
        kernel_hibernation: KernelHibernation::DisabledBySecretMemory(vec![SecretMemoryHolder {
            name: "Bitwarden".to_owned(),
            pid: ProcessId::known(6627),
            window_ownership: WindowOwnership::Windowless,
        }]),
        resume_device: ResumeDevice::Configured,
        blocking_inhibitors: Vec::new(),
        idle_action_setting: IdleActionSetting::Ignored,
        shutdown_schedule: ShutdownSchedule::NotScheduled,
        external_power: ExternalPower::Disconnected,
    }
}
