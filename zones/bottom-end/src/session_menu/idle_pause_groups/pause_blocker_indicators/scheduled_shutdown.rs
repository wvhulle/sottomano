use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::NodeName,
    notification_toasts::ongoing_toast::moment_text,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_figures,
    },
};
use sottomano_system_readings::login_session_presence::{
    idle_session_actions::IdleAction,
    kernel_sleep_obstacles::{ScheduledShutdown, ShutdownMoment, ShutdownSchedule},
};
use sottomano_toml_config::{Config, severity::Severity};

use super::super::IdleChainState;

pub(in super::super) const SCHEDULED_SHUTDOWN_NAME: &str = "Shutdown scheduled";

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

pub struct ScheduledShutdownRow {
    pub state: IndicatorState,
}

impl ScheduledShutdownRow {
    fn shown_title(shutdown: &ScheduledShutdown) -> &'static str {
        match shutdown.kind.as_str() {
            "poweroff" | "dry-poweroff" => "Power off scheduled",
            "reboot" | "dry-reboot" => "Reboot scheduled",
            "halt" | "dry-halt" => "Halt scheduled",
            _ => SCHEDULED_SHUTDOWN_NAME,
        }
    }
}

impl PanelNode for ScheduledShutdownRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent IdleChainState;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &Config,
            chain_state: &IdleChainState,
            clock: Clock,
        ) -> Element<'node, NodeStateMessage> {
            match chain_state
                .scheduled_shutdown()
                .map(|shutdown| shutdown.moment)
            {
                Some(ShutdownMoment::At(at)) => panel_figures(
                    &config.theme.font,
                    moment_text(at, clock.utc(), config.calendar.locale),
                )
                .style(SCHEDULED_SHUTDOWN_LOOK.text_style())
                .into(),
                Some(ShutdownMoment::Unreported) | None => Space::new().into(),
            }
        }

        fn icon_view<'node>(config: &Config, look: StatusLook) -> Element<'node, NodeStateMessage> {
            status_glyph(
                IconGlyph::from(Phosphor::Clock(Weight::Regular)),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let title = match from_parent.scheduled_shutdown() {
            Some(shutdown) => Self::shown_title(shutdown),
            None => SCHEDULED_SHUTDOWN_NAME,
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(title)
                    .icon(move |engagement| {
                        icon_view(config, SCHEDULED_SHUTDOWN_LOOK.engaged_as(engagement))
                    })
                    .value(value_view(config, from_parent, clock))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, SCHEDULED_SHUTDOWN_LOOK))
                .value(value_view(config, from_parent, clock))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent, clock),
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

impl CardedNode for ScheduledShutdownRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(SCHEDULED_SHUTDOWN_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(from_parent.pause_sections(IdleAction::PowerOff, clock))
    }
}
