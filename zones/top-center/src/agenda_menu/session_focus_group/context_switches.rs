use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use chrono::{DateTime, Utc};
use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, NodeAction, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    ShellSource,
    login_session_presence::focus_time_ledger::{Accounting, LAST_DAY, LAST_HOUR},
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};

use crate::agenda_menu::session_focus_group::{
    FocusIndicatorMessage, SessionFocusGroup, SessionFocusInput,
};

const WINDOW_SWITCHES_TITLE: &str = "Window switches";

pub struct ContextSwitchRate<'view> {
    pub accounting: Accounting<'view>,
}

impl ShellSource for ContextSwitchRate<'_> {}

impl ContextSwitchRate<'_> {
    fn per_hour(&self, now: DateTime<Utc>) -> usize {
        self.accounting
            .switches_within(LAST_HOUR.ending_at(now), now)
    }

    fn switch_limits(&self) -> SeverityLimits<usize> {
        let config = self.accounting.config;
        SeverityLimits {
            warning: usize::try_from(config.switches_per_hour.warning)
                .expect("usize holds a u32 on supported targets"),
            critical: usize::try_from(config.switches_per_hour.critical)
                .expect("usize holds a u32 on supported targets"),
        }
    }

    fn severity(&self, now: DateTime<Utc>) -> Severity {
        Crossing::Above.severity(&self.per_hour(now), &self.switch_limits())
    }

    fn switches_body(&self, now: DateTime<Utc>) -> SectionBody {
        let last_day = LAST_DAY.ending_at(now);
        let switches_last_day = self.accounting.switches_within(last_day, now);
        let active_last_day = self.accounting.screen_spent(last_day, now);
        let average_span = (switches_last_day > 0).then(|| {
            active_last_day
                / i32::try_from(switches_last_day)
                    .expect("a day holds fewer than i32::MAX focus switches")
        });

        SectionBody {
            caption: Caption::Captioned(
                "A switch is focusing another window, or the same window in another app or \
                 project; refocusing the same one doesn't count."
                    .to_owned(),
            ),
            content: SectionContent::Table(dictionary_table(
                [
                    Some(
                        LabeledValue::new(
                            "Switches in the last hour",
                            Quantity::count(self.per_hour(now)),
                        )
                        .level(
                            Crossing::Above.severity(&self.per_hour(now), &self.switch_limits()),
                        ),
                    ),
                    Some(LabeledValue::new(
                        "Switches in the last 24 hours",
                        Quantity::count(switches_last_day),
                    )),
                    average_span.map(|span| {
                        LabeledValue::new("Average time per window", ValueCell::duration(span))
                    }),
                    Some(LabeledValue::new(
                        "Active time in the last hour",
                        ValueCell::duration(
                            self.accounting.screen_spent(LAST_HOUR.ending_at(now), now),
                        ),
                    )),
                ]
                .into_iter()
                .flatten(),
            )),
        }
    }
}

impl<'view> From<SessionFocusInput<'view>> for ContextSwitchRate<'view> {
    fn from(input: SessionFocusInput<'view>) -> Self {
        ContextSwitchRate {
            accounting: input.focus_session.accounting,
        }
    }
}

pub struct ContextSwitches {
    pub state: ChildState,
    pub sections: BTreeMap<ContextSwitchesSection, SectionNode<ContextSwitches>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContextSwitchesSection {
    WindowSwitches,
}

impl Default for ContextSwitches {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                ContextSwitchesSection::WindowSwitches,
                SectionNode::<ContextSwitches>::listed(
                    WINDOW_SWITCHES_TITLE,
                    |_node, input, config, clock| {
                        Section::shell(
                            WINDOW_SWITCHES_TITLE,
                            &ContextSwitchRate::from(input),
                            config,
                            clock,
                            |switch_rate, _config, clock| switch_rate.switches_body(clock.utc()),
                        )
                    },
                ),
            )]),
        }
    }
}

impl Display for ContextSwitches {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Context switches")
    }
}

impl Index<ContextSwitchesSection> for ContextSwitches {
    type Output = SectionNode<ContextSwitches>;

    fn index(&self, section: ContextSwitchesSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ContextSwitches {
    type ChildKey = ContextSwitchesSection;
    type Child = SectionNode<ContextSwitches>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = SessionFocusInput<'parent>;
    type Message = FocusIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ContextSwitchesSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SessionFocusGroup> for ContextSwitches {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Shuffle(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: SessionFocusInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, FocusIndicatorMessage> {
        let look = StatusLook {
            severity: ContextSwitchRate::from(input).severity(input.now),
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
            panel_figures(
                &config.theme.font,
                format!("{}/h", ContextSwitchRate::from(input).per_hour(input.now)),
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
        self.state.indicator_mut().observed(
            ContextSwitchRate::from(input).severity(input.now),
            config,
            clock,
        )
    }
}
