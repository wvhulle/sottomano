use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    time::Duration,
};

use chrono::Locale;
use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::{
        indicator_drawing::failure_marker,
        node_tree::{ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode},
    },
    idle_chain::relative_idle_chain::StageSchedule,
    setting_indicators::SettingMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_keys::idle_pause_indicators::IdlePauseIndicatorKey,
    localized_text::localized_durations::duration_text,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_figures,
    },
};
use sottomano_system_readings::login_session_presence::{
    idle_session_actions::IdleAction, system_hibernate_delay::HibernateDelay,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    IdleChainState, IdlePauseGroups,
    stage_sections::{StageSection, stage_sections},
};

const FAILED_LOOK: StatusLook = StatusLook {
    activity: Activity::Off,
    severity: Severity::Critical,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HibernateDelayApply {
    Settled,
    Applying,
    Failed(String),
}

struct HibernateDelayReadout {
    readout_text: String,
    status_look: StatusLook,
}

fn hibernate_delay_readout(
    wanted_delay: Duration,
    system_delay: HibernateDelay,
    apply_progress: &HibernateDelayApply,
    locale: Locale,
) -> HibernateDelayReadout {
    match (system_delay, apply_progress) {
        (_, HibernateDelayApply::Applying) => HibernateDelayReadout {
            readout_text: "applying…".to_owned(),
            status_look: StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
        },
        (HibernateDelay::Configured(delay), _) if delay == wanted_delay => HibernateDelayReadout {
            readout_text: duration_text(delay, locale),
            status_look: StatusLook::default(),
        },
        (HibernateDelay::Configured(delay), _) => HibernateDelayReadout {
            readout_text: duration_text(delay, locale),
            status_look: StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
        },
        (HibernateDelay::BatteryEstimated, _) => HibernateDelayReadout {
            readout_text: "battery estimate".to_owned(),
            status_look: StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
        },
    }
}

pub enum SystemDelayShown {
    Shown {
        wanted_delay: Duration,
        system_delay: HibernateDelay,
    },
    Hidden,
}

pub enum DelayFailureShown<'chain_state> {
    Shown(&'chain_state str),
    Hidden,
}

impl IdleChainState {
    #[must_use]
    pub fn system_delay_shown(&self) -> SystemDelayShown {
        let StageSchedule::AsleepAfterStandby { asleep_for } =
            self.idle_chain().stages.hibernate.schedule
        else {
            return SystemDelayShown::Hidden;
        };
        let Some(system_delay) = self.hibernate_delay.get() else {
            return SystemDelayShown::Hidden;
        };
        if !asleep_for.is_zero()
            && (*system_delay != HibernateDelay::Configured(asleep_for)
                || self.hibernate_delay_apply == HibernateDelayApply::Applying)
        {
            SystemDelayShown::Shown {
                wanted_delay: asleep_for,
                system_delay: *system_delay,
            }
        } else {
            SystemDelayShown::Hidden
        }
    }

    #[must_use]
    pub fn delay_failure_shown(&self) -> DelayFailureShown<'_> {
        let StageSchedule::AsleepAfterStandby { .. } = self.idle_chain().stages.hibernate.schedule
        else {
            return DelayFailureShown::Hidden;
        };
        match &self.hibernate_delay_apply {
            HibernateDelayApply::Failed(failure_text) => DelayFailureShown::Shown(failure_text),
            HibernateDelayApply::Settled | HibernateDelayApply::Applying => {
                DelayFailureShown::Hidden
            }
        }
    }
}

fn shown_delay_readout(chain_state: &IdleChainState, locale: Locale) -> HibernateDelayReadout {
    match chain_state.system_delay_shown() {
        SystemDelayShown::Shown {
            wanted_delay,
            system_delay,
        } => hibernate_delay_readout(
            wanted_delay,
            system_delay,
            &chain_state.hibernate_delay_apply,
            locale,
        ),
        SystemDelayShown::Hidden => HibernateDelayReadout {
            readout_text: String::new(),
            status_look: StatusLook::default(),
        },
    }
}

pub struct SystemHibernateDelay {
    pub state: ChildState,
    pub sections: BTreeMap<StageSection, SectionNode<SystemHibernateDelay>>,
}

impl Default for SystemHibernateDelay {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: stage_sections(IdleAction::Hibernate),
        }
    }
}

impl From<&SystemHibernateDelay> for IdleAction {
    fn from(_indicator: &SystemHibernateDelay) -> Self {
        IdleAction::Hibernate
    }
}

impl Display for SystemHibernateDelay {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        IdlePauseIndicatorKey::SystemHibernateDelay.fmt(formatter)
    }
}

impl Index<StageSection> for SystemHibernateDelay {
    type Output = SectionNode<SystemHibernateDelay>;

    fn index(&self, section: StageSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SystemHibernateDelay {
    type ChildKey = StageSection;
    type Child = SectionNode<SystemHibernateDelay>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent IdleChainState;
    type Message = SettingMessage;

    fn child_keys(&self) -> impl Iterator<Item = StageSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<IdlePauseGroups> for SystemHibernateDelay {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &IdleChainState, _clock: Clock) -> Presence {
        match input.system_delay_shown() {
            SystemDelayShown::Shown { .. } => Presence::Listed,
            SystemDelayShown::Hidden => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Snowflake(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: &'node IdleChainState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SettingMessage> {
        status_glyph(
            self.node_glyph(),
            shown_delay_readout(input, config.calendar.locale).status_look,
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: &'node IdleChainState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, SettingMessage> {
        let readout = shown_delay_readout(input, config.calendar.locale);
        ControlledValue::Uncontrolled(
            panel_figures(&config.theme.font, readout.readout_text)
                .style(readout.status_look.text_style())
                .into(),
        )
    }
}

pub struct HibernateDelayFailure {
    pub state: ChildState,
    pub sections: BTreeMap<StageSection, SectionNode<HibernateDelayFailure>>,
}

impl Default for HibernateDelayFailure {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: stage_sections(IdleAction::Hibernate),
        }
    }
}

impl From<&HibernateDelayFailure> for IdleAction {
    fn from(_indicator: &HibernateDelayFailure) -> Self {
        IdleAction::Hibernate
    }
}

impl Display for HibernateDelayFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        IdlePauseIndicatorKey::HibernateDelayFailure.fmt(formatter)
    }
}

impl Index<StageSection> for HibernateDelayFailure {
    type Output = SectionNode<HibernateDelayFailure>;

    fn index(&self, section: StageSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for HibernateDelayFailure {
    type ChildKey = StageSection;
    type Child = SectionNode<HibernateDelayFailure>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent IdleChainState;
    type Message = SettingMessage;

    fn child_keys(&self) -> impl Iterator<Item = StageSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<IdlePauseGroups> for HibernateDelayFailure {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &IdleChainState, _clock: Clock) -> Presence {
        match input.delay_failure_shown() {
            DelayFailureShown::Shown(_) => Presence::Listed,
            DelayFailureShown::Hidden => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Warning(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: &'node IdleChainState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SettingMessage> {
        status_glyph(
            self.node_glyph(),
            FAILED_LOOK,
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _input: &'node IdleChainState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, SettingMessage> {
        ControlledValue::Uncontrolled(failure_marker(config, FAILED_LOOK))
    }
}
