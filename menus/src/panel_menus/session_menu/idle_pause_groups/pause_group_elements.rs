use corredo::gauges::DurationTimeline;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::{Section, hover_card_figure_payloads::timeline_widget},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{
        status_look::{Activity, StatusLook},
        themed_text::resolved_text_face,
    },
};
use sottomano_system_readings::login_session_presence::{
    idle_session_actions::IdleAction, kernel_sleep_obstacles::ShutdownSchedule,
    system_hibernate_delay::HibernateDelay,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    IdlePauseGroups, IdlePauseInteraction,
    hibernate_delay::{HibernateDelayFailure, SystemHibernateDelay},
    idle_timeline::{first_stage_text, idle_timeline},
    pause_blocker_indicators::{
        PauseBlocker, ScheduledShutdownIndicator, blocker_sections,
        sleep_state_answers::sleep_state_sections,
    },
    stage_schedule_cards::{ScreenOffOverride, schedule_section},
};
use crate::{
    group_indicators::{
        carded_row::CardedRow,
        glyph_headline::GlyphHeadline,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{ErasedIndicator, ErasedNode, Held, Indicator, IndicatorGroup, PanelNode},
        slider_control::{SliderActivity, slider_control_indicator::SliderIndicator},
        toggle_control::ToggleIndicator,
    },
    panel_menus::session_menu::idle_pause_groups::{
        HibernateDelayApply, IdlePauseMessage, StageSchedule, idle_notify_ladder::timer::IdleTimer,
    },
};

const IDLE_CHAIN_INSTANCE: &str = "chain";
const IDLE_CHAIN_TITLE: &str = "Idle";
const STAGE_SCHEDULE_TITLE: &str = "Schedule";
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
        Severity::Quiet | Severity::Normal | Severity::Good => match state.activity {
            Activity::Pending => 1,
            Activity::Off | Activity::On | Activity::Engaged => 0,
        },
    }
}

impl IdlePauseGroups {
    fn screen_off_override(&self, kind: IdleAction) -> ScreenOffOverride {
        match kind {
            IdleAction::ScreenOff => self.screen_off_override,
            IdleAction::Lock | IdleAction::Sleep | IdleAction::Hibernate | IdleAction::PowerOff => {
                ScreenOffOverride::FollowsSlider
            }
        }
    }

    fn stage_schedule_section(
        &self,
        section_title: &'static str,
        kind: IdleAction,
        clock: Clock,
    ) -> Section {
        schedule_section(
            section_title,
            self.resolved_chain_with(IdleTimer::shown_setting)
                .stage(kind),
            self.screen_off_override(kind),
            self.hibernate_delay.get().copied(),
            clock,
        )
    }

    fn pause_sections(&self, kind: IdleAction, clock: Clock) -> Vec<Section> {
        [self.stage_schedule_section(STAGE_SCHEDULE_TITLE, kind, clock)]
            .into_iter()
            .chain(self.sleep_obstacles.sections_described_by(|obstacles| {
                let sleep_states = if kind == IdleAction::Sleep {
                    sleep_state_sections(obstacles)
                } else {
                    Vec::new()
                };
                sleep_states
                    .into_iter()
                    .chain(blocker_sections(self.pause_blockers_for(kind)))
                    .collect()
            }))
            .collect()
    }

    fn shown_idle_timeline(&self, config: &Config, clock: Clock) -> DurationTimeline {
        idle_timeline(
            &self.resolved_chain_with(IdleTimer::shown_setting),
            clock,
            config.calendar.locale,
            resolved_text_face(&config.theme.font),
        )
    }

    fn timeline_sections(&self, config: &Config, clock: Clock) -> Vec<Section> {
        vec![Section::new(
            TIMELINE_SECTION_TITLE,
            timeline_widget(self.shown_idle_timeline(config, clock)),
        )]
    }

    fn blocker_group_sections(&self, pause: IdleAction) -> Vec<Section> {
        self.sleep_obstacles
            .hover_card_with(blocker_sections(self.pause_blockers_for(pause)))
    }

    fn headline_state(&self) -> StatusLook {
        self.pause_blockers
            .iter()
            .map(PauseBlocker::status_look)
            .max_by_key(|state| headline_rank(*state))
            .unwrap_or(StatusLook::default())
    }
}

impl IdlePauseGroups {
    fn hibernate_delay_nodes(&self, clock: Clock) -> Vec<ErasedNode<'_>> {
        let StageSchedule::AsleepAfterStandby { asleep_for } =
            self.idle_chain().stage(IdleAction::Hibernate).schedule
        else {
            return Vec::new();
        };
        let section_card = move || {
            self.pause_sections(IdleAction::Hibernate, clock)
                .into_iter()
                .map(ErasedNode::from)
                .collect()
        };
        let mut rows = Vec::new();
        if let Some(system_delay) = self.hibernate_delay.get()
            && !asleep_for.is_zero()
            && (*system_delay != HibernateDelay::Configured(asleep_for)
                || self.hibernate_delay_apply == HibernateDelayApply::Applying)
        {
            rows.push(
                ErasedIndicator(CardedRow {
                    row: SystemHibernateDelay {
                        wanted_delay: asleep_for,
                        system_delay: *system_delay,
                        apply_progress: &self.hibernate_delay_apply,
                    },
                    describe: section_card,
                })
                .into(),
            );
        }
        if let HibernateDelayApply::Failed(failure_text) = &self.hibernate_delay_apply {
            rows.push(
                ErasedIndicator(CardedRow {
                    row: HibernateDelayFailure { failure_text },
                    describe: section_card,
                })
                .into(),
            );
        }
        rows
    }

    fn stage_nodes(&self, pause: IdleAction, clock: Clock) -> Vec<ErasedNode<'_>> {
        let standby = (pause == IdleAction::Sleep).then(|| {
            ErasedIndicator(ToggleIndicator {
                toggle: self.external_power_standby_toggle(),
                interaction: IdlePauseInteraction::ToggleExternalPowerStandby,
                card: Vec::new(),
            })
            .into()
        });
        let timeout_slider = ErasedIndicator(SliderIndicator {
            slider: &self.pause(pause).timer.control,
            on_control: move |message| IdlePauseInteraction::Timer(pause, message),
            describe: move |_| self.pause_sections(pause, clock),
        })
        .into();
        let blockers = self.pause_blockers_for(pause).map(move |blocker| {
            ErasedIndicator(CardedRow {
                row: blocker,
                describe: move || {
                    self.blocker_group_sections(pause)
                        .into_iter()
                        .map(ErasedNode::from)
                        .collect()
                },
            })
            .into()
        });
        let hibernate = match pause {
            IdleAction::Hibernate => self.hibernate_delay_nodes(clock),
            _ => Vec::new(),
        };
        let scheduled_shutdown = match self.sleep_obstacles.get() {
            Some(obstacles) if pause == IdleAction::PowerOff => {
                match &obstacles.shutdown_schedule {
                    ShutdownSchedule::Scheduled(shutdown) => Some(shutdown),
                    ShutdownSchedule::NotScheduled => None,
                }
            }
            _ => None,
        };
        let shutdown = scheduled_shutdown.map(|shutdown| {
            ErasedIndicator(CardedRow {
                row: ScheduledShutdownIndicator { shutdown },
                describe: move || {
                    self.pause_sections(IdleAction::PowerOff, clock)
                        .into_iter()
                        .map(ErasedNode::from)
                        .collect()
                },
            })
            .into()
        });
        standby
            .into_iter()
            .chain([timeout_slider])
            .chain(blockers)
            .chain(hibernate)
            .chain(shutdown)
            .collect()
    }
}

pub struct IdleTimeline<'model> {
    pub idle_pause: &'model IdlePauseGroups,
}

impl<'model> PanelNode<'model> for IdleTimeline<'model> {
    type Message = IdlePauseMessage;
    type Interaction = IdlePauseInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Timeline")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ClockCountdown(Weight::Regular).into())
    }

    fn children(&self, config: &'model Config, clock: Clock) -> Vec<Section> {
        self.idle_pause.timeline_sections(config, clock)
    }
}

impl<'model> Indicator<'model> for IdleTimeline<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(first_stage_text(
                &self
                    .idle_pause
                    .resolved_chain_with(IdleTimer::shown_setting),
                config.calendar.locale,
            )),
            ..IndicatorReadout::default()
        }
    }
}

impl<'model> PanelNode<'model> for &'model IdlePauseGroups {
    type Message = IdlePauseMessage;
    type Interaction = IdlePauseInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IDLE_CHAIN_TITLE)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Moon(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<ErasedNode<'model>> {
        let idle_pause = *self;
        [ErasedIndicator(IdleTimeline { idle_pause }).into()]
            .into_iter()
            .chain(
                IdleAction::ALL
                    .into_iter()
                    .flat_map(|pause| idle_pause.stage_nodes(pause, clock)),
            )
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model IdlePauseGroups {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::durable(IndicatorGroupFamily::IdleTimeouts, IDLE_CHAIN_INSTANCE)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IDLE_CHAIN_TITLE),
            status: self.headline_state(),
        })
    }
}
