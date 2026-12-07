use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
    notification_toasts::ongoing_toast::moment_text,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::login_session_presence::{
    idle_session_actions::IdleAction,
    kernel_sleep_obstacles::{ScheduledShutdown, ShutdownMoment, ShutdownSchedule},
};
use sottomano_toml_config::{Config, severity::Severity};

use super::super::IdleReadings;
use crate::group_indicators::node_tree::{
    CardedNode, IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode,
    PlacedReading,
};

pub(in super::super) const SCHEDULED_SHUTDOWN_NAME: &str = "Shutdown scheduled";

const SCHEDULED_SHUTDOWN_LOOK: StatusLook = StatusLook {
    activity: Activity::On,
    severity: Severity::Warning,
};

impl IdleReadings {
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
    type Input<'input> = PlacedReading<'input, IdleReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: PlacedReading<'node, IdleReadings>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &Config,
            readings: &IdleReadings,
            clock: Clock,
        ) -> Element<'node, NodeStateMessage> {
            match readings
                .scheduled_shutdown()
                .map(|shutdown| shutdown.moment)
            {
                Some(ShutdownMoment::At(at)) => panel_text(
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

        let title = match input.reading.scheduled_shutdown() {
            Some(shutdown) => Self::shown_title(shutdown),
            None => SCHEDULED_SHUTDOWN_NAME,
        };
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(title)
                    .icon(move |engagement| {
                        icon_view(config, SCHEDULED_SHUTDOWN_LOOK.engaged_as(engagement))
                    })
                    .value(value_view(config, input.reading, clock))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, SCHEDULED_SHUTDOWN_LOOK))
                .value(value_view(config, input.reading, clock))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading, clock),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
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
        input: Self::Input<'node>,
    ) -> HoverCard {
        self.gestures(config, input)
            .hover_card(input.reading.pause_sections(IdleAction::PowerOff, clock))
    }
}
