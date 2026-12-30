use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::{NodeAlert, ToastSource},
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, NodeAction, SectionNode, panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{
        Caption, Section, SectionBody, SectionContent, hover_card_figure_payloads::timeline_widget,
    },
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::StatusLook,
        themed_text::{panel_text, resolved_text_face},
    },
};
use sottomano_toml_config::Config;

use super::{FocusTimeline, break_log::BreakLog};
use crate::agenda_menu::session_focus_group::{
    FocusIndicatorMessage, SessionFocusGroup, SessionFocusInput, focus_alerts::break_action_buttons,
};

const LAST_DAY_TITLE: &str = "Last 24 hours";
const SETTINGS_TITLE: &str = "Settings";

fn timeline_alert(
    input: SessionFocusInput<'_>,
    config: &Config,
) -> NodeAlert<ChildEvent<FocusIndicatorMessage>> {
    let severity = input.focus_session.severity(input.now);
    NodeAlert::new(
        severity,
        ToastSource::State {
            toast: input.focus_session.long_session_toast(
                severity,
                input.now,
                config.calendar.locale,
            ),
            action_buttons: break_action_buttons().into(),
        },
    )
}

pub struct FocusTimelineChart {
    pub state: ChildState,
    pub sections: BTreeMap<FocusTimelineChartSection, SectionNode<FocusTimelineChart>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FocusTimelineChartSection {
    LastDay,
    Settings,
}

impl Default for FocusTimelineChart {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    FocusTimelineChartSection::LastDay,
                    SectionNode::<FocusTimelineChart>::listed(
                        LAST_DAY_TITLE,
                        |_node, input, config, clock| {
                            Section::shell(
                                LAST_DAY_TITLE,
                                &input.focus_session,
                                config,
                                clock,
                                |focus_session, config, clock| SectionBody {
                                    caption: Caption::Uncaptioned,
                                    content: SectionContent::Drawn(timeline_widget(
                                        FocusTimeline {
                                            focus_session: *focus_session,
                                        }
                                        .timeline(
                                            clock.utc(),
                                            config.calendar.locale,
                                            resolved_text_face(&config.theme.font),
                                        ),
                                    )),
                                },
                            )
                        },
                    ),
                ),
                (
                    FocusTimelineChartSection::Settings,
                    SectionNode::<FocusTimelineChart>::listed(
                        SETTINGS_TITLE,
                        |_node, input, config, clock| {
                            Section::shell(
                                SETTINGS_TITLE,
                                &input.focus_session,
                                config,
                                clock,
                                |focus_session, _config, _clock| {
                                    BreakLog {
                                        accounting: focus_session.accounting,
                                    }
                                    .focus_settings()
                                },
                            )
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for FocusTimelineChart {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Timeline")
    }
}

impl Index<FocusTimelineChartSection> for FocusTimelineChart {
    type Output = SectionNode<FocusTimelineChart>;

    fn index(&self, section: FocusTimelineChartSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for FocusTimelineChart {
    type ChildKey = FocusTimelineChartSection;
    type Child = SectionNode<FocusTimelineChart>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = SessionFocusInput<'parent>;
    type Message = FocusIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = FocusTimelineChartSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SessionFocusGroup> for FocusTimelineChart {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ChartBar(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: SessionFocusInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, FocusIndicatorMessage> {
        let look = StatusLook {
            severity: input.focus_session.severity(input.now),
            ..StatusLook::default()
        };
        status_glyph(
            self.node_glyph(),
            self.state.indicator().recovery.shown_look(look, clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: SessionFocusInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, FocusIndicatorMessage> {
        ControlledValue::Uncontrolled(
            panel_text(
                &config.theme.font,
                FocusTimeline {
                    focus_session: input.focus_session,
                }
                .break_due_text(input.now, config.calendar.locale),
            )
            .into(),
        )
    }

    fn reading_changed(
        &mut self,
        input: SessionFocusInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<FocusIndicatorMessage>> {
        self.state.raised(
            timeline_alert(input, config),
            self.to_string(),
            config,
            clock,
            input.group_state,
        )
    }
}
