use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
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
    hover_cards::hover_card_body::Section,
    localized_text::localized_durations::duration_text,
    shell_theme::{engaged_looks::status_glyph, themed_text::panel_figures},
};
use sottomano_system_readings::login_session_presence::focus_time_ledger::BudgetStanding;
use sottomano_toml_config::Config;

use super::daily_totals_gauge::{FocusUnitListing, UnitSpendRecord};
use crate::agenda_menu::session_focus_group::{
    FocusIndicatorMessage, SessionFocusGroup, SessionFocusInput,
};

const SCREEN_TITLE: &str = "Screen";
const APPLICATIONS_TITLE: &str = "Applications";
const PROJECTS_TITLE: &str = "Projects";

pub struct DailyTotals {
    pub state: ChildState,
    pub sections: BTreeMap<DailyTotalsSection, SectionNode<DailyTotals>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DailyTotalsSection {
    Screen,
    Applications,
    Projects,
}

impl Default for DailyTotals {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    DailyTotalsSection::Screen,
                    SectionNode::<DailyTotals>::listed(
                        SCREEN_TITLE,
                        |_node, input, config, clock| {
                            Section::shell(
                                SCREEN_TITLE,
                                input.daily_totals,
                                config,
                                clock,
                                |gauge, _config, _clock| gauge.screen(),
                            )
                        },
                    ),
                ),
                (
                    DailyTotalsSection::Applications,
                    SectionNode::<DailyTotals> {
                        title: APPLICATIONS_TITLE,
                        presence: |_node, input| {
                            input
                                .daily_totals
                                .listing_presence(FocusUnitListing::Applications)
                        },
                        draw: |_node, input, config, clock| {
                            Section::shell(
                                APPLICATIONS_TITLE,
                                input.daily_totals,
                                config,
                                clock,
                                |gauge, _config, _clock| {
                                    UnitSpendRecord::body(
                                        &gauge.unit_records(FocusUnitListing::Applications),
                                    )
                                },
                            )
                        },
                    },
                ),
                (
                    DailyTotalsSection::Projects,
                    SectionNode::<DailyTotals> {
                        title: PROJECTS_TITLE,
                        presence: |_node, input| {
                            input
                                .daily_totals
                                .listing_presence(FocusUnitListing::Projects)
                        },
                        draw: |_node, input, config, clock| {
                            Section::shell(
                                PROJECTS_TITLE,
                                input.daily_totals,
                                config,
                                clock,
                                |gauge, _config, _clock| {
                                    UnitSpendRecord::body(
                                        &gauge.unit_records(FocusUnitListing::Projects),
                                    )
                                },
                            )
                        },
                    },
                ),
            ]),
        }
    }
}

impl Display for DailyTotals {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Daily focus budget")
    }
}

impl Index<DailyTotalsSection> for DailyTotals {
    type Output = SectionNode<DailyTotals>;

    fn index(&self, section: DailyTotalsSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DailyTotals {
    type ChildKey = DailyTotalsSection;
    type Child = SectionNode<DailyTotals>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = SessionFocusInput<'parent>;
    type Message = FocusIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = DailyTotalsSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SessionFocusGroup> for DailyTotals {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::HourglassMedium(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: SessionFocusInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, FocusIndicatorMessage> {
        let recovery = &self.state.indicator().recovery;
        status_glyph(
            self.node_glyph(),
            recovery.shown_look(input.daily_totals.look(), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: SessionFocusInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, FocusIndicatorMessage> {
        let totals = input.daily_totals;
        let recovery = &self.state.indicator().recovery;
        let shown_value = if let Some(quota) = totals.worst() {
            Gauge::new(
                quota.used,
                recovery.shown_look(totals.look(), clock),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        } else {
            let coarse = |length| duration_text(length, config.calendar.locale);
            let spent = coarse(totals.screen_spent);
            panel_figures(
                &config.theme.font,
                match &totals.screen_budget {
                    BudgetStanding::Budgeted(status) => {
                        format!("{spent} / {}", coarse(status.budget))
                    }
                    BudgetStanding::Unbudgeted => spent,
                },
            )
            .into()
        };
        ControlledValue::Uncontrolled(shown_value)
    }

    fn reading_changed(
        &mut self,
        input: SessionFocusInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<FocusIndicatorMessage>> {
        self.state.raised(
            input.daily_totals.alert(),
            self.to_string(),
            config,
            clock,
            input.group_state,
        )
    }
}
