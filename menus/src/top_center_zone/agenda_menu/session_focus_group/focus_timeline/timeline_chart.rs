use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::{Section, hover_card_figure_payloads::timeline_widget},
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::StatusLook,
        themed_text::{panel_text, resolved_text_face},
    },
};
use sottomano_toml_config::Config;

use super::break_log::BreakLog;
use crate::{
    group_indicators::{
        indicator_alert::NodeAlert,
        node_tree::{
            HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, PanelItem, PanelNode,
        },
    },
    top_center_zone::agenda_menu::session_focus_group::{
        FocusAlertMessage, PlacedReading, SessionFocusReadings, focus_alerts::break_action_buttons,
    },
};

pub const FOCUS_TIMELINE_NAME: &str = "Timeline";

pub struct FocusTimelineChart {
    pub state: IndicatorState,
}

impl FocusTimelineChart {
    pub fn alert(
        &self,
        readings: &SessionFocusReadings,
        config: &Config,
        clock: Clock,
    ) -> NodeAlert<FocusAlertMessage> {
        let focus_session = readings.focus_session(config);
        let now = clock.utc();
        let severity = focus_session.severity(now);
        NodeAlert::from(severity)
            .with_state_toast(focus_session.long_session_toast(
                severity,
                now,
                config.calendar.locale,
            ))
            .with_action_buttons(break_action_buttons())
    }
}

impl PanelNode for FocusTimelineChart {
    type Message = FocusAlertMessage;
    type Input<'input> = PlacedReading<'input, SessionFocusReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: PlacedReading<'node, SessionFocusReadings>,
    ) -> Element<'node, FocusAlertMessage> {
        fn value_view<'node>(
            config: &Config,
            readings: &SessionFocusReadings,
            clock: Clock,
        ) -> Element<'node, FocusAlertMessage> {
            panel_text(
                &config.theme.font,
                readings
                    .focus_timeline(config)
                    .break_due_text(clock.utc(), config.calendar.locale),
            )
            .into()
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &SessionFocusReadings,
            clock: Clock,
        ) -> Element<'node, FocusAlertMessage> {
            status_glyph(
                Phosphor::ChartBar(Weight::Regular).into(),
                StatusLook {
                    severity: readings.focus_session(config).severity(clock.utc()),
                    ..StatusLook::default()
                },
                config.theme.font.icon_size_px,
            )
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, input.reading, clock))
                    .value(value_view(config, input.reading, clock))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, input.reading, clock))
                .value(value_view(config, input.reading, clock))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading, clock),
        }
    }

    fn update(
        &mut self,
        message: FocusAlertMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<FocusAlertMessage> {
        match message {
            FocusAlertMessage::State(message) => self.state.update(message),
            FocusAlertMessage::BreakStarted(_) | FocusAlertMessage::WarningSnoozed => {
                NodeAction::None
            }
        }
    }
}

impl HoverCarded for FocusTimelineChart {
    type CardInput<'input> = PlacedReading<'input, SessionFocusReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(FOCUS_TIMELINE_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            let accounting = readings
                .tracker
                .ledger
                .accounted(&config.panel_menus.agenda.session_focus);
            vec![
                Section::new(
                    "Last 24 hours",
                    timeline_widget(readings.focus_timeline(config).timeline(
                        clock.utc(),
                        config.calendar.locale,
                        resolved_text_face(&config.theme.font),
                    )),
                ),
                BreakLog { accounting }.focus_settings(),
            ]
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
