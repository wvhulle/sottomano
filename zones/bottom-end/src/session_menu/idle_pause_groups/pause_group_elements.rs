use std::iter::once;

use corredo::{
    gauges::DurationTimeline,
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
            PanelItem, PanelNode,
        },
        slider_control::SliderActivity,
    },
    idle_chain::idle_notify_ladder::timer::IdleTimer,
    menu_update::ScreenOffOverride,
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
            hover_card_figure_payloads::timeline_widget, shown_hover_card::HoverCard,
        },
        latest_source_value::combined_section,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::{panel_figures, resolved_text_face},
    },
};
use sottomano_system_readings::login_session_presence::idle_session_actions::IdleAction;
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    IdleChainState,
    idle_timeline::{first_stage_text, idle_timeline},
    pause_blocker_indicators::{
        PauseBlocker, blocker_sections, sleep_state_answers::sleep_state_section,
    },
    stage_schedule_cards::schedule_body,
};

pub(super) const IDLE_CHAIN_INSTANCE: &str = "chain";
pub(super) const IDLE_CHAIN_TITLE: &str = "Idle";
pub(super) const TIMELINE_NAME: &str = "Timeline";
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

impl IdleChainState {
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
        combined_section(
            section_title,
            &self.sleep_obstacles,
            &self.hibernate_delay,
            |_sleep_obstacles, _hibernate_delay| {
                schedule_body(
                    self.resolved_chain_with(IdleTimer::shown_setting)
                        .stage(kind),
                    self.screen_off_override(kind),
                    self.hibernate_delay.get().copied(),
                    clock,
                )
            },
        )
    }

    #[must_use]
    pub fn pause_sections(&self, kind: IdleAction, clock: Clock) -> Vec<Section> {
        let sleep_states = match kind {
            IdleAction::Sleep => vec![self.sleep_obstacles.section(sleep_state_section)],
            IdleAction::Lock
            | IdleAction::ScreenOff
            | IdleAction::Hibernate
            | IdleAction::PowerOff => Vec::new(),
        };
        once(self.stage_schedule_section(STAGE_SCHEDULE_TITLE, kind, clock))
            .chain(sleep_states)
            .chain(blocker_sections(
                &self.sleep_obstacles,
                &self.idle_inhibitors,
                &self.idle_inhibition,
                self.pause_blockers_for(kind),
            ))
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

    #[must_use]
    pub fn timeline_sections(&self, config: &Config, clock: Clock) -> Vec<Section> {
        vec![combined_section(
            TIMELINE_SECTION_TITLE,
            &self.sleep_obstacles,
            &self.hibernate_delay,
            |_sleep_obstacles, _hibernate_delay| SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Drawn(timeline_widget(
                    self.shown_idle_timeline(config, clock),
                )),
            },
        )]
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

pub struct IdleTimelineRow {
    pub state: IndicatorState,
}

impl PanelNode for IdleTimelineRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent IdleChainState;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &Config,
            chain_state: &IdleChainState,
        ) -> Element<'node, NodeStateMessage> {
            panel_figures(
                &config.theme.font,
                first_stage_text(
                    &chain_state.resolved_chain_with(IdleTimer::shown_setting),
                    config.calendar.locale,
                ),
            )
            .into()
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::ClockCountdown(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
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

impl CardedNode for IdleTimelineRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(TIMELINE_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(from_parent.timeline_sections(config, clock))
    }
}
