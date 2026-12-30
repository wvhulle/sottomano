use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        ChildEvent, ChildState, IndicatorNode, NodeAction, Presence, SectionNode,
        panel_node::PanelNode,
    },
    setting_indicators::SettingMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_keys::idle_pause_indicators::IdlePauseIndicatorKey,
    notification_toasts::ongoing_toast::moment_text,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_figures,
    },
};
use sottomano_system_readings::login_session_presence::{
    idle_session_actions::IdleAction,
    kernel_sleep_obstacles::{ScheduledShutdown, ShutdownMoment, ShutdownSchedule},
};
use sottomano_toml_config::{Config, severity::Severity};

use super::super::{
    IdleChainState, IdlePauseGroups,
    stage_sections::{StageSection, stage_sections},
};

const SCHEDULED_SHUTDOWN_LOOK: StatusLook = StatusLook {
    activity: Activity::On,
    severity: Severity::Warning,
};

impl IdleChainState {
    #[must_use]
    pub fn scheduled_shutdown(&self) -> Option<&ScheduledShutdown> {
        match &self.sleep_obstacles.get()?.shutdown_schedule {
            ShutdownSchedule::Scheduled(shutdown) => Some(shutdown),
            ShutdownSchedule::NotScheduled => None,
        }
    }
}

fn scheduled_title(shutdown: &ScheduledShutdown) -> &'static str {
    match shutdown.kind.as_str() {
        "poweroff" | "dry-poweroff" => "Power off scheduled",
        "reboot" | "dry-reboot" => "Reboot scheduled",
        "halt" | "dry-halt" => "Halt scheduled",
        _ => IdlePauseIndicatorKey::ScheduledShutdown.title(),
    }
}

pub struct ScheduledShutdownIndicator {
    pub state: ChildState,
    pub title: &'static str,
    pub sections: BTreeMap<StageSection, SectionNode<ScheduledShutdownIndicator>>,
}

impl Default for ScheduledShutdownIndicator {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            title: IdlePauseIndicatorKey::ScheduledShutdown.title(),
            sections: stage_sections(IdleAction::PowerOff),
        }
    }
}

impl From<&ScheduledShutdownIndicator> for IdleAction {
    fn from(_indicator: &ScheduledShutdownIndicator) -> Self {
        IdleAction::PowerOff
    }
}

impl Display for ScheduledShutdownIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.title)
    }
}

impl Index<StageSection> for ScheduledShutdownIndicator {
    type Output = SectionNode<ScheduledShutdownIndicator>;

    fn index(&self, section: StageSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ScheduledShutdownIndicator {
    type ChildKey = StageSection;
    type Child = SectionNode<ScheduledShutdownIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent IdleChainState;
    type Message = SettingMessage;

    fn child_keys(&self) -> impl Iterator<Item = StageSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<IdlePauseGroups> for ScheduledShutdownIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &IdleChainState, _clock: Clock) -> Presence {
        match input.scheduled_shutdown() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Clock(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: &'node IdleChainState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SettingMessage> {
        status_glyph(
            self.node_glyph(),
            SCHEDULED_SHUTDOWN_LOOK,
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: &'node IdleChainState,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, SettingMessage> {
        match input.scheduled_shutdown().map(|shutdown| shutdown.moment) {
            Some(ShutdownMoment::At(at)) => ControlledValue::Uncontrolled(
                panel_figures(
                    &config.theme.font,
                    moment_text(at, clock.utc(), config.calendar.locale),
                )
                .style(SCHEDULED_SHUTDOWN_LOOK.text_style())
                .into(),
            ),
            Some(ShutdownMoment::Unreported) | None => ControlledValue::Absent,
        }
    }

    fn reading_changed(
        &mut self,
        input: &IdleChainState,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<SettingMessage>> {
        self.title = input.scheduled_shutdown().map_or(
            IdlePauseIndicatorKey::ScheduledShutdown.title(),
            scheduled_title,
        );
        NodeAction::None
    }
}
