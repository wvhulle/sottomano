use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::{NodeAlert, ToastSource},
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, PanelItem, PanelNode,
        ToastingState,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::{
        Caption, Section, SectionBody, SectionContent, hover_card_figure_payloads::timeline_widget,
        shown_hover_card::HoverCard,
    },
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
use crate::agenda_menu::session_focus_group::{
    FocusAlertMessage, SessionFocusState, focus_alerts::break_action_buttons,
};

pub const FOCUS_TIMELINE_NAME: &str = "Timeline";

pub struct FocusTimelineChart {
    pub state: ToastingState,
}

impl FocusTimelineChart {
    pub fn alert(
        focus_state: &SessionFocusState,
        config: &Config,
        clock: Clock,
    ) -> NodeAlert<FocusAlertMessage> {
        let focus_session = focus_state.focus_session(config);
        let now = clock.utc();
        let severity = focus_session.severity(now);
        NodeAlert::new(
            severity,
            ToastSource::State {
                toast: focus_session.long_session_toast(severity, now, config.calendar.locale),
                action_buttons: break_action_buttons().into(),
            },
        )
    }
}

impl PanelNode for FocusTimelineChart {
    type Message = FocusAlertMessage;
    type FromParent<'parent> = &'parent SessionFocusState;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, FocusAlertMessage> {
        fn value_view<'node>(
            config: &Config,
            focus_state: &SessionFocusState,
            clock: Clock,
        ) -> Element<'node, FocusAlertMessage> {
            panel_text(
                &config.theme.font,
                focus_state
                    .focus_timeline(config)
                    .break_due_text(clock.utc(), config.calendar.locale),
            )
            .into()
        }

        fn icon_view<'node>(
            state: &IndicatorState,
            config: &Config,
            focus_state: &SessionFocusState,
            clock: Clock,
        ) -> Element<'node, FocusAlertMessage> {
            status_glyph(
                Phosphor::ChartBar(Weight::Regular).into(),
                state.recovery.shown_look(
                    StatusLook {
                        severity: focus_state.focus_session(config).severity(clock.utc()),
                        ..StatusLook::default()
                    },
                    clock,
                ),
                config.theme.font.icon_size_px,
            )
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| {
                        icon_view(&self.state.indicator, config, from_parent, clock)
                    })
                    .value(value_view(config, from_parent, clock))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(icon_view(&self.state.indicator, config, from_parent, clock))
                    .value(value_view(config, from_parent, clock))
                    .view(&self.state.indicator, parent_state, config)
            }
            DrawPlacement::Handle(_) => value_view(config, from_parent, clock),
        }
    }

    fn update(
        &mut self,
        message: FocusAlertMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<FocusAlertMessage> {
        match message {
            FocusAlertMessage::State(message) => self.state.update(message, parent_state),
            FocusAlertMessage::BreakStarted(_) | FocusAlertMessage::WarningSnoozed => {
                NodeAction::None
            }
        }
    }
}

impl CardedNode for FocusTimelineChart {
    fn name(&self) -> NodeName {
        NodeName::fixed(FOCUS_TIMELINE_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let focus_state = from_parent;
        let sections = vec![
            Section::shell(
                "Last 24 hours",
                focus_state,
                config,
                clock,
                |focus_state, config, clock| SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Drawn(timeline_widget(
                        focus_state.focus_timeline(config).timeline(
                            clock.utc(),
                            config.calendar.locale,
                            resolved_text_face(&config.theme.font),
                        ),
                    )),
                },
            ),
            Section::shell(
                "Settings",
                focus_state,
                config,
                clock,
                |focus_state, config, _clock| {
                    BreakLog {
                        accounting: focus_state
                            .tracker
                            .ledger
                            .accounted(&config.panel_menus.agenda.focus_session),
                    }
                    .focus_settings()
                },
            ),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
