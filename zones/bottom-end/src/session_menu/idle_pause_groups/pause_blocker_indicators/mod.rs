use std::iter::once;

use sottomano_surfaces::{
    hover_cards::hover_card_body::{Caption, SectionBody, SectionContent},
    indicator_keys::idle_pause_indicators::IdlePauseIndicatorKey,
};
use sottomano_system_ids::ProcessId;

use super::IdleChainState;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BlockerOrigin {
    Kernel,
    SleepState,
    SleepLock,
    ShutdownLock,
    LogindIdleAction,
    IdleTimers,
}

impl BlockerOrigin {
    pub(super) const fn title(self) -> &'static str {
        match self {
            BlockerOrigin::Kernel => "Kernel",
            BlockerOrigin::SleepState => "Sleep state",
            BlockerOrigin::SleepLock => "Sleep",
            BlockerOrigin::ShutdownLock => "Power-down",
            BlockerOrigin::LogindIdleAction => "logind idle action",
            BlockerOrigin::IdleTimers => "Idle timers",
        }
    }
}

impl BlockerCause {
    const fn origin(self) -> BlockerOrigin {
        match self {
            BlockerCause::KernelSecretMemory
            | BlockerCause::KernelBootFlag
            | BlockerCause::KernelLockdown
            | BlockerCause::KernelUnidentified
            | BlockerCause::KernelUninspected => BlockerOrigin::Kernel,
            BlockerCause::LogindRefusal => BlockerOrigin::SleepState,
            BlockerCause::SleepLock => BlockerOrigin::SleepLock,
            BlockerCause::ShutdownLock => BlockerOrigin::ShutdownLock,
            BlockerCause::LogindIdleLock => BlockerOrigin::LogindIdleAction,
            BlockerCause::ScreenSaverHold | BlockerCause::UnnamedIdleHold => {
                BlockerOrigin::IdleTimers
            }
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
pub(super) const fn pause_title(pause: IdleAction) -> &'static str {
    match pause {
        IdleAction::Lock => IdlePauseIndicatorKey::Lock,
        IdleAction::ScreenOff => IdlePauseIndicatorKey::ScreenOff,
        IdleAction::Sleep => IdlePauseIndicatorKey::Standby,
        IdleAction::Hibernate => IdlePauseIndicatorKey::Hibernate,
        IdleAction::PowerOff => IdlePauseIndicatorKey::PowerDown,
    }
    .title()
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

fn blocker_body<'chain>(
    first_blocker: &'chain PauseBlocker,
    further_blockers: impl Iterator<Item = &'chain PauseBlocker>,
) -> SectionBody {
    let blockers = once(first_blocker).chain(further_blockers);
    let blocker_table = if first_blocker.cause == BlockerCause::KernelSecretMemory {
        headed_table(
            [
                ColumnHeading::titled("PID"),
                ColumnHeading::titled("Window").align_x(Horizontal::Left),
            ],
            blockers,
        )
    } else {
        headed_table(
            [ColumnHeading::titled("Why").align_x(Horizontal::Left)],
            blockers,
        )
    };
    SectionBody {
        caption: Caption::Captioned(first_blocker.cause.section_caption().into()),
        content: SectionContent::Table(blocker_table),
    }
}

impl IdleChainState {
    pub(super) fn stage_blockers(
        &self,
        stage: IdleAction,
        origin: BlockerOrigin,
    ) -> impl Iterator<Item = &PauseBlocker> {
        self.pause_blockers_for(stage)
            .filter(move |blocker| blocker.cause.origin() == origin)
    }

    pub(super) fn blocker_section(&self, stage: IdleAction, origin: BlockerOrigin) -> Section {
        let title = origin.title();
        let mut blockers = self.stage_blockers(stage, origin);
        let Some(first_blocker) = blockers.next() else {
            return Section::note(title, "nothing blocks this step");
        };
        let body = blocker_body(first_blocker, blockers);
        match first_blocker.cause {
            BlockerCause::ScreenSaverHold => self
                .idle_inhibitors
                .titled_section(title, |_inhibitors| body),
            BlockerCause::UnnamedIdleHold => self
                .idle_inhibition
                .titled_section(title, |_inhibition| body),
            BlockerCause::KernelSecretMemory
            | BlockerCause::KernelBootFlag
            | BlockerCause::KernelLockdown
            | BlockerCause::KernelUnidentified
            | BlockerCause::KernelUninspected
            | BlockerCause::LogindRefusal
            | BlockerCause::SleepLock
            | BlockerCause::ShutdownLock
            | BlockerCause::LogindIdleLock => self
                .sleep_obstacles
                .titled_section(title, |_obstacles| body),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TimerArming {
    Armed,
    Unarmed,
}
