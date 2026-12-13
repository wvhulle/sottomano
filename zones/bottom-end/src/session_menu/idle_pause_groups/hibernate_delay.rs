use std::time::Duration;

use chrono::Locale;
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::{
    group_indicators::{
        indicator_drawing::failure_marker,
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
            PanelItem, PanelNode,
        },
    },
    idle_chain::relative_idle_chain::StageSchedule,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::NodeName,
    localized_text::localized_durations::duration_text,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_figures,
    },
};
use sottomano_system_readings::login_session_presence::{
    idle_session_actions::IdleAction, system_hibernate_delay::HibernateDelay,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::IdleChainState;

pub(super) const SYSTEM_HIBERNATE_DELAY_NAME: &str = "System hibernate delay";
pub(super) const HIBERNATE_DELAY_FAILURE_NAME: &str = "Hibernate delay not changed";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HibernateDelayApply {
    Settled,
    Applying,
    Failed(String),
}

struct HibernateDelayFace {
    readout_text: String,
    status_look: StatusLook,
}

fn hibernate_delay_face(
    wanted_delay: Duration,
    system_delay: HibernateDelay,
    apply_progress: &HibernateDelayApply,
    locale: Locale,
) -> HibernateDelayFace {
    match (system_delay, apply_progress) {
        (_, HibernateDelayApply::Applying) => HibernateDelayFace {
            readout_text: "applying…".to_owned(),
            status_look: StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
        },
        (HibernateDelay::Configured(delay), _) if delay == wanted_delay => HibernateDelayFace {
            readout_text: duration_text(delay, locale),
            status_look: StatusLook::default(),
        },
        (HibernateDelay::Configured(delay), _) => HibernateDelayFace {
            readout_text: duration_text(delay, locale),
            status_look: StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
        },
        (HibernateDelay::BatteryEstimated, _) => HibernateDelayFace {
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
            self.idle_chain().stage(IdleAction::Hibernate).schedule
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
        let StageSchedule::AsleepAfterStandby { .. } =
            self.idle_chain().stage(IdleAction::Hibernate).schedule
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

pub struct SystemHibernateDelayRow {
    pub state: IndicatorState,
}

impl SystemHibernateDelayRow {
    fn shown_face(chain_state: &IdleChainState, locale: Locale) -> HibernateDelayFace {
        match chain_state.system_delay_shown() {
            SystemDelayShown::Shown {
                wanted_delay,
                system_delay,
            } => hibernate_delay_face(
                wanted_delay,
                system_delay,
                &chain_state.hibernate_delay_apply,
                locale,
            ),
            SystemDelayShown::Hidden => HibernateDelayFace {
                readout_text: String::new(),
                status_look: StatusLook::default(),
            },
        }
    }
}

impl PanelNode for SystemHibernateDelayRow {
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
            let face = SystemHibernateDelayRow::shown_face(chain_state, config.calendar.locale);
            panel_figures(&config.theme.font, face.readout_text)
                .style(face.status_look.text_style())
                .into()
        }

        fn icon_view<'node>(config: &Config, look: StatusLook) -> Element<'node, NodeStateMessage> {
            status_glyph(
                IconGlyph::from(Phosphor::Snowflake(Weight::Regular)),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = Self::shown_face(from_parent, config.calendar.locale).status_look;
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |engagement| icon_view(config, look.engaged_as(engagement)))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, look))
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

impl CardedNode for SystemHibernateDelayRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(SYSTEM_HIBERNATE_DELAY_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(from_parent.pause_sections(IdleAction::Hibernate, clock))
    }
}

pub struct HibernateDelayFailureRow {
    pub state: IndicatorState,
}

const FAILED_LOOK: StatusLook = StatusLook {
    activity: Activity::Off,
    severity: Severity::Critical,
};

impl PanelNode for HibernateDelayFailureRow {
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
            match chain_state.delay_failure_shown() {
                DelayFailureShown::Shown(_) => failure_marker(config, FAILED_LOOK),
                DelayFailureShown::Hidden => Space::new().into(),
            }
        }

        fn icon_view<'node>(config: &Config, look: StatusLook) -> Element<'node, NodeStateMessage> {
            status_glyph(
                IconGlyph::from(Phosphor::Warning(Weight::Regular)),
                look,
                config.theme.font.icon_size_px,
            )
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |engagement| icon_view(config, FAILED_LOOK.engaged_as(engagement)))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, FAILED_LOOK))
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

impl CardedNode for HibernateDelayFailureRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(HIBERNATE_DELAY_FAILURE_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(from_parent.pause_sections(IdleAction::Hibernate, clock))
    }
}
