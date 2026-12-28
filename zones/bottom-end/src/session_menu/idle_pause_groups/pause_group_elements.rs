use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{gauges::DurationTimeline, popovers::ControlledValue, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{ChildState, IndicatorNode, SectionNode, panel_node::PanelNode},
        slider_control::SliderActivity,
    },
    idle_chain::idle_notify_ladder::timer::IdleTimer,
    menu_update::ScreenOffOverride,
    setting_indicators::SettingMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent,
            hover_card_figure_payloads::timeline_widget,
        },
        latest_source_value::combined_section,
    },
    indicator_keys::idle_pause_indicators::IdlePauseIndicatorKey,
    shell_theme::{
        status_look::{Activity, StatusLook},
        themed_text::{panel_figures, resolved_text_face},
    },
};
use sottomano_system_readings::login_session_presence::idle_session_actions::IdleAction;
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    IdleChainState, IdlePauseGroups,
    idle_timeline::{first_stage_text, idle_timeline},
    pause_blocker_indicators::PauseBlocker,
    stage_schedule_cards::schedule_body,
    stage_sections::STAGE_SCHEDULE_TITLE,
};

const TIMELINE_SECTION_TITLE: &str = "From last input";

pub(super) fn pause_glyph(pause: IdleAction) -> Phosphor {
    match pause {
        IdleAction::Lock => Phosphor::Lock(Weight::Regular),
        IdleAction::ScreenOff => Phosphor::Monitor(Weight::Regular),
        IdleAction::Sleep => Phosphor::Bed(Weight::Regular),
        IdleAction::Hibernate => Phosphor::Snowflake(Weight::Regular),
        IdleAction::PowerOff => Phosphor::Power(Weight::Regular),
    }
}

pub(super) fn stage_slider_glyph(stage: IdleAction) -> fn(f32, SliderActivity) -> Phosphor {
    match stage {
        IdleAction::Lock => |_, activity| Phosphor::Lock(activity.into()),
        IdleAction::ScreenOff => |_, activity| Phosphor::Monitor(activity.into()),
        IdleAction::Sleep => |_, activity| Phosphor::Bed(activity.into()),
        IdleAction::Hibernate => |_, activity| Phosphor::Snowflake(activity.into()),
        IdleAction::PowerOff => |_, activity| Phosphor::Power(activity.into()),
    }
}

fn headline_rank(state: StatusLook) -> u8 {
    match state.severity {
        Severity::Critical => 2,
        Severity::Warning => 1,
        Severity::Quiet | Severity::Normal => match state.activity {
            Activity::Pending => 1,
            Activity::Off | Activity::On | Activity::Engaged => 0,
        },
    }
}

impl IdleChainState {
    fn screen_off_override(&self, kind: IdleAction) -> ScreenOffOverride {
        match kind {
            IdleAction::ScreenOff => self.screen_off_override,
            IdleAction::Lock | IdleAction::Sleep | IdleAction::Hibernate | IdleAction::PowerOff => {
                ScreenOffOverride::FollowsSlider
            }
        }
    }

    pub(super) fn stage_schedule_section(&self, kind: IdleAction, clock: Clock) -> Section {
        combined_section(
            STAGE_SCHEDULE_TITLE,
            &self.sleep_obstacles,
            &self.hibernate_delay,
            |_sleep_obstacles, hibernate_delay| {
                schedule_body(
                    self.resolved_chain_with(IdleTimer::shown_setting).stages[kind],
                    self.screen_off_override(kind),
                    *hibernate_delay,
                    clock,
                )
            },
        )
    }

    fn shown_idle_timeline(&self, config: &Config, clock: Clock) -> DurationTimeline {
        idle_timeline(
            &self.resolved_chain_with(IdleTimer::shown_setting),
            clock,
            config.calendar.locale,
            resolved_text_face(&config.theme.font),
        )
    }

    fn timeline_section(&self, config: &Config, clock: Clock) -> Section {
        combined_section(
            TIMELINE_SECTION_TITLE,
            &self.sleep_obstacles,
            &self.hibernate_delay,
            |_sleep_obstacles, _hibernate_delay| SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Drawn(timeline_widget(
                    self.shown_idle_timeline(config, clock),
                )),
            },
        )
    }

    #[must_use]
    pub fn stage_look(&self, stage: IdleAction, slider_look: StatusLook) -> StatusLook {
        self.pause_blockers_for(stage)
            .map(PauseBlocker::status_look)
            .fold(slider_look, |shown_look, blocker_look| {
                if headline_rank(blocker_look) > headline_rank(shown_look) {
                    blocker_look
                } else {
                    shown_look
                }
            })
    }

    pub fn headline_state(&self) -> StatusLook {
        self.pause_blockers
            .iter()
            .map(PauseBlocker::status_look)
            .max_by_key(|state| headline_rank(*state))
            .unwrap_or(StatusLook::default())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IdleTimelineSection {
    FromLastInput,
}

pub struct IdleTimelineIndicator {
    pub state: ChildState,
    pub sections: BTreeMap<IdleTimelineSection, SectionNode<IdleTimelineIndicator>>,
}

impl Default for IdleTimelineIndicator {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                IdleTimelineSection::FromLastInput,
                SectionNode::<IdleTimelineIndicator>::listed(
                    TIMELINE_SECTION_TITLE,
                    |_node, input, config, clock| input.timeline_section(config, clock),
                ),
            )]),
        }
    }
}

impl Display for IdleTimelineIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        IdlePauseIndicatorKey::Timeline.fmt(formatter)
    }
}

impl Index<IdleTimelineSection> for IdleTimelineIndicator {
    type Output = SectionNode<IdleTimelineIndicator>;

    fn index(&self, section: IdleTimelineSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for IdleTimelineIndicator {
    type ChildKey = IdleTimelineSection;
    type Child = SectionNode<IdleTimelineIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent IdleChainState;
    type Message = SettingMessage;

    fn child_keys(&self) -> impl Iterator<Item = IdleTimelineSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<IdlePauseGroups> for IdleTimelineIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: &'node IdleChainState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SettingMessage> {
        IconGlyph::from(Phosphor::ClockCountdown(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: &'node IdleChainState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, SettingMessage> {
        ControlledValue::Uncontrolled(
            panel_figures(
                &config.theme.font,
                first_stage_text(
                    &input.resolved_chain_with(IdleTimer::shown_setting),
                    config.calendar.locale,
                ),
            )
            .into(),
        )
    }
}
