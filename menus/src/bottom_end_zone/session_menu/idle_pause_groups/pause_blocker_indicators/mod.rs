pub(super) mod scheduled_shutdown;
pub(super) mod sleep_obstacle_blockers;
pub(super) mod sleep_state_answers;

use std::borrow::Cow;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, alignment::Horizontal};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, headed_table, hover_card_source_delivery::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::login_session_presence::{
    idle_session_actions::IdleAction, kernel_sleep_obstacles::WindowOwnership,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::IdleReadings;
use crate::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode,
};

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockerKey {
    pub pause: IdleAction,
    pub holder: String,
}

impl From<&PauseBlocker> for BlockerKey {
    fn from(blocker: &PauseBlocker) -> Self {
        BlockerKey {
            pause: blocker.pause,
            holder: blocker.holder.clone(),
        }
    }
}

pub struct PauseBlockerRow {
    pub blocker: PauseBlocker,
    pub state: IndicatorState,
}

impl PauseBlockerRow {
    pub fn sections(&self, readings: &IdleReadings) -> Vec<Section> {
        readings.sleep_obstacles.hover_card_with(blocker_sections(
            readings.pause_blockers_for(self.blocker.pause),
        ))
    }

    pub fn value_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        panel_text(
            &config.theme.font,
            self.blocker.blocked_phrase().into_owned(),
        )
        .style(self.blocker.status_look().text_style())
        .into()
    }
}

impl PanelNode for PauseBlockerRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent IdleReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config, look: StatusLook) -> Element<'node, NodeStateMessage> {
            status_glyph(
                IconGlyph::from(Phosphor::Warning(Weight::Regular)),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = self.blocker.status_look();
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |engagement| icon_view(config, look.engaged_as(engagement)))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, look))
                .value(self.value_view(config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for PauseBlockerRow {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.blocker.holder.clone()))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(self.sections(from_parent))
    }
}
