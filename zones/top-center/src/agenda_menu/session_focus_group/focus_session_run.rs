use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use chrono::TimeDelta;
use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, NodeAction, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::Section,
    localized_text::localized_durations::duration_text,
    shell_theme::{
        engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_toml_config::Config;

use crate::agenda_menu::session_focus_group::{
    FocusIndicatorMessage, SessionFocusGroup, SessionFocusInput,
};

const CURRENT_SESSION_TITLE: &str = "Current session";
const SESSION_ALERTS_TITLE: &str = "Session alerts";

pub struct FocusSessionRun {
    pub state: ChildState,
    pub sections: BTreeMap<FocusSessionRunSection, SectionNode<FocusSessionRun>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FocusSessionRunSection {
    CurrentSession,
    SessionAlerts,
}

impl Default for FocusSessionRun {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    FocusSessionRunSection::CurrentSession,
                    SectionNode::<FocusSessionRun> {
                        title: CURRENT_SESSION_TITLE,
                        presence: |_node, input| match input
                            .focus_session
                            .current_session_body(input.now)
                        {
                            Some(_) => Presence::Listed,
                            None => Presence::Unlisted,
                        },
                        draw: |_node, input, config, clock| {
                            Section::shell(
                                CURRENT_SESSION_TITLE,
                                &input.focus_session,
                                config,
                                clock,
                                |session, _config, clock| {
                                    session
                                        .current_session_body(clock.utc())
                                        .expect("the session is listed only while it has rows")
                                },
                            )
                        },
                    },
                ),
                (
                    FocusSessionRunSection::SessionAlerts,
                    SectionNode::<FocusSessionRun>::listed(
                        SESSION_ALERTS_TITLE,
                        |_node, input, config, clock| {
                            Section::shell(
                                SESSION_ALERTS_TITLE,
                                &input.focus_session,
                                config,
                                clock,
                                |session, _config, _clock| session.session_alerts(),
                            )
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for FocusSessionRun {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Current focus")
    }
}

impl Index<FocusSessionRunSection> for FocusSessionRun {
    type Output = SectionNode<FocusSessionRun>;

    fn index(&self, section: FocusSessionRunSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for FocusSessionRun {
    type ChildKey = FocusSessionRunSection;
    type Child = SectionNode<FocusSessionRun>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = SessionFocusInput<'parent>;
    type Message = FocusIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = FocusSessionRunSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SessionFocusGroup> for FocusSessionRun {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: SessionFocusInput<'_>, _clock: Clock) -> Presence {
        Presence::Unlisted
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::UserFocus(Weight::Regular).into()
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
            match input
                .focus_session
                .run_length(input.now)
                .map(|run_length| TimeDelta::minutes(run_length.num_minutes()))
            {
                Some(whole_minutes) if !whole_minutes.is_zero() => panel_figures(
                    &config.theme.font,
                    duration_text(whole_minutes, config.calendar.locale),
                )
                .into(),
                Some(_) | None => Space::new().into(),
            },
        )
    }

    fn reading_changed(
        &mut self,
        input: SessionFocusInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<FocusIndicatorMessage>> {
        self.state.raised(
            input.focus_session.alert(clock, config.calendar.locale),
            self.to_string(),
            config,
            clock,
            input.group_state,
        )
    }
}
