use sottomano_surfaces::hover_cards::{
    hover_card_body::{Caption, SectionBody, SectionContent},
    latest_source_value::LatestSourceValue,
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::login_session_presence::{
    compositor_idle_inhibition::CompositorIdleInhibitionSource,
    kernel_sleep_obstacles::SleepObstaclesSource,
    screensaver_bus_idle_inhibitors::ScreenSaverInhibitorsSource,
};
pub(super) mod scheduled_shutdown;
pub(super) mod sleep_obstacle_blockers;
pub(super) mod sleep_state_answers;

use iced::alignment::Horizontal;
use sottomano_surfaces::{
    hover_cards::{
        hover_card_body::{Section, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
    },
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::login_session_presence::{
    idle_session_actions::IdleAction, kernel_sleep_obstacles::WindowOwnership,
};
use sottomano_toml_config::severity::Severity;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockerCause {
    KernelSecretMemory,
    KernelBootFlag,
    KernelLockdown,
    KernelUnidentified,
    KernelUninspected,
    LogindRefusal,
    SleepLock,
    ShutdownLock,
    LogindIdleLock,
    ScreenSaverHold,
    UnnamedIdleHold,
}

impl BlockerCause {
    fn section_heading(self) -> &'static str {
        match self {
            BlockerCause::KernelSecretMemory
            | BlockerCause::KernelBootFlag
            | BlockerCause::KernelLockdown
            | BlockerCause::KernelUnidentified
            | BlockerCause::KernelUninspected => "Kernel",
            BlockerCause::LogindRefusal => "Sleep state",
            BlockerCause::SleepLock => "Sleep",
            BlockerCause::ShutdownLock => "Power-down",
            BlockerCause::LogindIdleLock => "logind idle action",
            BlockerCause::ScreenSaverHold | BlockerCause::UnnamedIdleHold => "Idle timers",
        }
    }

    fn section_caption(self) -> &'static str {
        match self {
            BlockerCause::KernelSecretMemory => {
                "The kernel disables hibernation while these apps hold secret memory."
            }
            BlockerCause::KernelBootFlag => {
                "The kernel disables hibernation because of how it was booted."
            }
            BlockerCause::KernelLockdown => {
                "The kernel disables hibernation while lockdown is active."
            }
            BlockerCause::KernelUnidentified => {
                "Disabled by the kernel. No boot flag, lockdown or secret memory was found."
            }
            BlockerCause::KernelUninspected => {
                "Disabled by the kernel. Enable the NixOS module to see which app caused it."
            }
            BlockerCause::LogindRefusal => "As answered by logind.",
            BlockerCause::SleepLock => "These apps hold a logind lock that blocks sleep.",
            BlockerCause::ShutdownLock => "These apps hold a logind lock that blocks shutdown.",
            BlockerCause::LogindIdleLock => {
                "These apps hold a logind lock that stops logind's own idle action."
            }
            BlockerCause::ScreenSaverHold => {
                "These apps asked the compositor to hold idle timers, as seen since sottomano \
                 started. Apps using Wayland's idle-inhibit protocol can't be listed."
            }
            BlockerCause::UnnamedIdleHold => {
                "The compositor held idle timers the last time you were idle, but no app asked for \
                 that over the ScreenSaver bus since sottomano started. The holder uses Wayland's \
                 idle-inhibit protocol or asked before sottomano started."
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleActionBlocking {
    StopsArmedAction,
    LeavesActionRunning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PauseBlocker {
    pub pause: IdleAction,
    pub holder: String,
    pub why: String,
    pub cause: BlockerCause,
    pub action_blocking: IdleActionBlocking,
    pub holder_process: HolderProcessIdentity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HolderProcessIdentity {
    Identified(HolderProcess),
    NotIdentified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HolderProcess {
    pub pid: ProcessId,
    pub window_ownership: WindowOwnership,
}

#[must_use]
pub(super) fn pause_title(pause: IdleAction) -> &'static str {
    match pause {
        IdleAction::Lock => "Lock",
        IdleAction::ScreenOff => "Screen off",
        IdleAction::Sleep => "Standby",
        IdleAction::Hibernate => "Hibernate",
        IdleAction::PowerOff => "Power-down",
    }
}

impl PauseBlocker {
    pub(super) fn status_look(&self) -> StatusLook {
        match (self.action_blocking, self.cause) {
            (IdleActionBlocking::StopsArmedAction, _) => StatusLook {
                severity: Severity::Critical,
                ..StatusLook::default()
            },
            (
                IdleActionBlocking::LeavesActionRunning,
                BlockerCause::LogindIdleLock
                | BlockerCause::ScreenSaverHold
                | BlockerCause::UnnamedIdleHold,
            ) => StatusLook::default(),
            (IdleActionBlocking::LeavesActionRunning, _) => StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
        }
    }
}

impl From<&PauseBlocker> for TableRecord<1> {
    fn from(pause_blocker: &PauseBlocker) -> Self {
        TableRecord::with_cells(
            pause_blocker.holder.clone(),
            [pause_blocker.why.clone().into()],
        )
    }
}

impl From<&PauseBlocker> for TableRecord<2> {
    fn from(blocker: &PauseBlocker) -> Self {
        let (pid_text, window_text) = match blocker.holder_process {
            HolderProcessIdentity::Identified(process) => (
                process.pid.to_string(),
                match process.window_ownership {
                    WindowOwnership::OwnsWindow => "open",
                    WindowOwnership::Windowless => "none",
                }
                .to_owned(),
            ),
            HolderProcessIdentity::NotIdentified => (String::new(), String::new()),
        };
        TableRecord::with_cells(
            blocker.holder.clone(),
            [pid_text.into(), window_text.into()],
        )
    }
}

pub(super) fn blocker_sections<'view>(
    sleep_obstacles: &LatestSourceValue<SleepObstaclesSource>,
    idle_inhibitors: &LatestSourceValue<ScreenSaverInhibitorsSource>,
    idle_inhibition: &LatestSourceValue<CompositorIdleInhibitionSource>,
    blockers: impl IntoIterator<Item = &'view PauseBlocker>,
) -> Vec<Section> {
    let blockers: Vec<&PauseBlocker> = blockers.into_iter().collect();
    let mut causes: Vec<BlockerCause> = Vec::new();
    for blocker in &blockers {
        if !causes.contains(&blocker.cause) {
            causes.push(blocker.cause);
        }
    }
    causes
        .into_iter()
        .map(|cause| {
            let rows = blockers
                .iter()
                .copied()
                .filter(|blocker| blocker.cause == cause);
            let blocker_table = if cause == BlockerCause::KernelSecretMemory {
                headed_table(
                    [
                        ColumnHeading::titled("PID"),
                        ColumnHeading::titled("Window").align_x(Horizontal::Left),
                    ],
                    rows,
                )
            } else {
                headed_table(
                    [ColumnHeading::titled("Why").align_x(Horizontal::Left)],
                    rows,
                )
            };
            let heading = cause.section_heading();
            let caption = cause.section_caption();
            let blocker_body = SectionBody {
                caption: Caption::Captioned(caption.into()),
                content: SectionContent::Table(blocker_table),
            };
            match cause {
                BlockerCause::ScreenSaverHold => {
                    idle_inhibitors.titled_section(heading, |_| blocker_body)
                }
                BlockerCause::UnnamedIdleHold => {
                    idle_inhibition.titled_section(heading, |_| blocker_body)
                }
                BlockerCause::KernelSecretMemory
                | BlockerCause::KernelBootFlag
                | BlockerCause::KernelLockdown
                | BlockerCause::KernelUnidentified
                | BlockerCause::KernelUninspected
                | BlockerCause::LogindRefusal
                | BlockerCause::SleepLock
                | BlockerCause::ShutdownLock
                | BlockerCause::LogindIdleLock => {
                    sleep_obstacles.titled_section(heading, |_| blocker_body)
                }
            }
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TimerArming {
    Armed,
    Unarmed,
}
