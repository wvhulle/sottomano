use sottomano_surfaces::{glyph_icons::icon_glyph::IconGlyph, indicator_group_identity::NodeName};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};
pub(super) mod sleep_obstacle_blockers;
pub(super) mod sleep_state_answers;

use std::{borrow::Cow, iter::once};

use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
    },
    notification_toasts::ongoing_toast::moment_text,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::login_session_presence::{
    idle_session_actions::IdleAction,
    kernel_sleep_obstacles::{ScheduledShutdown, ShutdownMoment, WindowOwnership},
};

use crate::group_indicators::indicator_drawing::{
    IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BlockerCause {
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
}

impl BlockerCause {
    fn section_heading(self) -> (&'static str, &'static str) {
        match self {
            BlockerCause::KernelSecretMemory => (
                "Kernel",
                "The kernel disables hibernation while these apps hold secret memory.",
            ),
            BlockerCause::KernelBootFlag => (
                "Kernel",
                "The kernel disables hibernation because of how it was booted.",
            ),
            BlockerCause::KernelLockdown => (
                "Kernel",
                "The kernel disables hibernation while lockdown is active.",
            ),
            BlockerCause::KernelUnidentified => (
                "Kernel",
                "Disabled by the kernel. No boot flag, lockdown or secret memory was found.",
            ),
            BlockerCause::KernelUninspected => (
                "Kernel",
                "Disabled by the kernel. Enable the NixOS module to see which app caused it.",
            ),
            BlockerCause::LogindRefusal => ("Sleep state", "As answered by logind."),
            BlockerCause::SleepLock => {
                ("Sleep", "These apps hold a logind lock that blocks sleep.")
            }
            BlockerCause::ShutdownLock => (
                "Power-down",
                "These apps hold a logind lock that blocks shutdown.",
            ),
            BlockerCause::LogindIdleLock => (
                "logind idle action",
                "These apps hold a logind lock that stops logind's own idle action.",
            ),
            BlockerCause::ScreenSaverHold => (
                "Idle timers",
                "These apps asked the compositor to hold idle timers, as seen since sottomano \
                 started. Apps using Wayland's idle-inhibit protocol can't be listed.",
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum IdleActionBlocking {
    StopsArmedAction,
    LeavesActionRunning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PauseBlocker {
    pub pause: IdleAction,
    pub holder: String,
    pub why: String,
    pub cause: BlockerCause,
    pub action_blocking: IdleActionBlocking,
    pub holder_process: HolderProcessIdentity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HolderProcessIdentity {
    Identified(HolderProcess),
    NotIdentified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct HolderProcess {
    pub pid: u32,
    pub window_ownership: WindowOwnership,
}

impl PauseBlocker {
    fn blocked_phrase(&self) -> Cow<'static, str> {
        match (self.cause, self.pause) {
            (BlockerCause::ScreenSaverHold, pause) => format!("{} held", pause_title(pause)).into(),
            (BlockerCause::LogindIdleLock, _) => "Idle action held".into(),
            (_, IdleAction::Hibernate) => "No hibernate".into(),
            (_, IdleAction::PowerOff) => "No power-down".into(),
            (_, _) => "No sleep".into(),
        }
    }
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
                BlockerCause::LogindIdleLock | BlockerCause::ScreenSaverHold,
            ) => StatusLook::default(),
            (IdleActionBlocking::LeavesActionRunning, _) => StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
        }
    }

    pub(super) fn hover_card(&self) -> Vec<Section> {
        blocker_sections(once(self)).into_iter().collect::<Vec<_>>()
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

pub(super) struct ScheduledShutdownIndicator<'view> {
    pub shutdown: &'view ScheduledShutdown,
}

impl ScheduledShutdownIndicator<'_> {}

pub(super) fn blocker_sections<'view>(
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
            let (heading, caption) = cause.section_heading();
            Section::new(SectionTitle::captioned(heading, caption), blocker_table)
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TimerArming {
    Armed,
    Unarmed,
}

impl<'model> PanelNode<'model> for &'model PauseBlocker {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(self.holder.clone()))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Warning(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let status_look: StatusLook = self.status_look();
        status_look
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for &'model PauseBlocker {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(self.blocked_phrase().into_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

impl<'model> PanelNode<'model> for ScheduledShutdownIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(match self.shutdown.kind.as_str() {
            "poweroff" | "dry-poweroff" => "Power off scheduled",
            "reboot" | "dry-reboot" => "Reboot scheduled",
            "halt" | "dry-halt" => "Halt scheduled",
            _ => "Shutdown scheduled",
        })
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Clock(Weight::Regular).into())
    }

    fn status(&self) -> StatusLook {
        StatusLook {
            severity: Severity::Warning,
            ..StatusLook::default()
        }
    }
}

impl<'model> Indicator<'model> for ScheduledShutdownIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match self.shutdown.moment {
                ShutdownMoment::At(at) => {
                    ReadoutLabel::Labeled(moment_text(at, clock.utc(), config.calendar.locale))
                }
                ShutdownMoment::Unreported => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }
}
