use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{CardedNode, DrawPlacement, IndicatorState, PanelNode},
    row_selection::RowSelection,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::login_session_presence::idle_session_actions::{
    IdleAction, StagedValue,
};
use sottomano_toml_config::Config;

use super::{
    IdlePauseGroups, IdlePauseMessage,
    hibernate_delay::{DelayFailureShown, SystemDelayShown},
    pause_group_elements::IDLE_CHAIN_TITLE,
    stage_timer_row::StageTimerRow,
};

impl IdlePauseGroups {
    fn stage_rows_view<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        StagedValue {
            stage,
            value: timer_row,
        }: StagedValue<&'node StageTimerRow>,
        place: DrawPlacement,
        selection: RowSelection,
        placed: &impl Fn(&IndicatorState, Element<'node, IdlePauseMessage>) -> Placed,
    ) -> Vec<Placed> {
        let standby = match stage {
            IdleAction::Sleep
                if selection.admits(self.standby.state.effective_pin(&self.state)) =>
            {
                vec![placed(
                    &self.standby.state,
                    self.standby
                        .view(config, clock, place, &self.chain_state, &self.state)
                        .map(IdlePauseMessage::Standby),
                )]
            }
            IdleAction::Sleep
            | IdleAction::Lock
            | IdleAction::ScreenOff
            | IdleAction::Hibernate
            | IdleAction::PowerOff => Vec::new(),
        };
        let timer = selection
            .admits(timer_row.state.effective_pin(&self.state))
            .then(|| {
                placed(
                    &timer_row.state,
                    timer_row
                        .view(config, clock, place, &self.chain_state, &self.state)
                        .map(move |message| IdlePauseMessage::StageTimer(stage, message)),
                )
            });
        let hibernate_rows = match stage {
            IdleAction::Hibernate => {
                self.hibernate_rows_view(config, clock, place, selection, &placed)
            }
            IdleAction::Lock | IdleAction::ScreenOff | IdleAction::Sleep | IdleAction::PowerOff => {
                Vec::new()
            }
        };
        let shutdown = match stage {
            IdleAction::PowerOff
                if selection.admits(self.scheduled_shutdown.state.effective_pin(&self.state)) =>
            {
                self.chain_state
                    .scheduled_shutdown()
                    .map(|_| {
                        placed(
                            &self.scheduled_shutdown.state,
                            self.scheduled_shutdown
                                .view(config, clock, place, &self.chain_state, &self.state)
                                .map(IdlePauseMessage::ScheduledShutdown),
                        )
                    })
                    .into_iter()
                    .collect()
            }
            IdleAction::PowerOff
            | IdleAction::Lock
            | IdleAction::ScreenOff
            | IdleAction::Sleep
            | IdleAction::Hibernate => Vec::new(),
        };
        standby
            .into_iter()
            .chain(timer)
            .chain(hibernate_rows)
            .chain(shutdown)
            .collect()
    }

    fn hibernate_rows_view<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        selection: RowSelection,
        placed: &impl Fn(&IndicatorState, Element<'node, IdlePauseMessage>) -> Placed,
    ) -> Vec<Placed> {
        let system_delay = match self.chain_state.system_delay_shown() {
            SystemDelayShown::Shown { .. }
                if selection
                    .admits(self.system_hibernate_delay.state.effective_pin(&self.state)) =>
            {
                vec![placed(
                    &self.system_hibernate_delay.state,
                    self.system_hibernate_delay
                        .view(config, clock, place, &self.chain_state, &self.state)
                        .map(IdlePauseMessage::SystemHibernateDelay),
                )]
            }
            SystemDelayShown::Shown { .. } | SystemDelayShown::Hidden => Vec::new(),
        };
        let failure = match self.chain_state.delay_failure_shown() {
            DelayFailureShown::Shown(_)
                if selection.admits(
                    self.hibernate_delay_failure
                        .state
                        .effective_pin(&self.state),
                ) =>
            {
                vec![placed(
                    &self.hibernate_delay_failure.state,
                    self.hibernate_delay_failure
                        .view(config, clock, place, &self.chain_state, &self.state)
                        .map(IdlePauseMessage::HibernateDelayFailure),
                )]
            }
            DelayFailureShown::Shown(_) | DelayFailureShown::Hidden => Vec::new(),
        };
        system_delay.into_iter().chain(failure).collect()
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, IdlePauseMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            RowSelection::Listed,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    pub(super) fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        selection: RowSelection,
        placed: impl Fn(&IndicatorState, Element<'node, IdlePauseMessage>) -> Placed,
    ) -> Vec<Placed> {
        let timeline = selection
            .admits(self.timeline.state.effective_pin(&self.state))
            .then(|| {
                placed(
                    &self.timeline.state,
                    self.timeline
                        .view(config, clock, place, &self.chain_state, &self.state)
                        .map(IdlePauseMessage::Timeline),
                )
            });
        timeline
            .into_iter()
            .chain(self.timer_rows.iter().flat_map(|staged_timer_row| {
                self.stage_rows_view(config, clock, staged_timer_row, place, selection, &placed)
            }))
            .collect()
    }
}

impl IdlePauseGroups {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IDLE_CHAIN_TITLE)
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let row_input = &self.chain_state;
        if let Some(StagedValue {
            value: timer_row, ..
        }) = self.timer_rows.iter().find(
            |StagedValue {
                 value: timer_row, ..
             }| *row == timer_row.name(),
        ) {
            return Some(timer_row.hover_card(config, clock, row_input, &self.state));
        }
        match row {
            name if *name == self.timeline.name() => {
                Some(
                    self.timeline
                        .hover_card(config, clock, row_input, &self.state),
                )
            }
            name if *name == self.standby.name() => {
                Some(
                    self.standby
                        .hover_card(config, clock, row_input, &self.state),
                )
            }
            name if *name == self.system_hibernate_delay.name() => Some(
                self.system_hibernate_delay
                    .hover_card(config, clock, row_input, &self.state),
            ),
            name if *name == self.hibernate_delay_failure.name() => Some(
                self.hibernate_delay_failure
                    .hover_card(config, clock, row_input, &self.state),
            ),
            name if *name == self.scheduled_shutdown.name() => Some(
                self.scheduled_shutdown
                    .hover_card(config, clock, row_input, &self.state),
            ),
            _ => None,
        }
    }
}
