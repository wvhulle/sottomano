use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::login_session_presence::idle_session_actions::IdleAction;
use sottomano_toml_config::Config;

use super::{
    IdlePauseGroups, IdlePauseMessage,
    hibernate_delay::{DelayFailureShown, SystemDelayShown},
    pause_blocker_indicators::BlockerKey,
    pause_group_elements::IDLE_CHAIN_TITLE,
};
use crate::{
    bottom_end_zone::session_menu::{RowSelection, idle_pause_groups::IdleReadings},
    group_indicators::node_tree::{IndicatorState, NodePlace, PanelNode, PlacedReading},
};

impl IdlePauseGroups {
    fn row_input(&self, place: NodePlace) -> PlacedReading<'_, IdleReadings> {
        PlacedReading {
            reading: &self.readings,
            place,
        }
    }

    fn stage_rows_view<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        stage: IdleAction,
        place: NodePlace,
        selection: RowSelection,
        placed: &impl Fn(&IndicatorState, Element<'node, IdlePauseMessage>) -> Placed,
    ) -> Vec<Placed> {
        let standby = match stage {
            IdleAction::Sleep if selection.admits(self.standby.state.effective_pin()) => {
                vec![placed(
                    &self.standby.state,
                    self.standby
                        .view(config, clock, self.row_input(place))
                        .map(IdlePauseMessage::Standby),
                )]
            }
            IdleAction::Sleep
            | IdleAction::Lock
            | IdleAction::ScreenOff
            | IdleAction::Hibernate
            | IdleAction::PowerOff => Vec::new(),
        };
        let timer_row = self.timer_row(stage);
        let timer = selection.admits(timer_row.state.effective_pin()).then(|| {
            placed(
                &timer_row.state,
                timer_row
                    .view(config, clock, self.row_input(place))
                    .map(move |message| IdlePauseMessage::StageTimer(stage, message)),
            )
        });
        let blockers = self
            .blocker_rows
            .iter()
            .filter(move |row| {
                row.blocker.pause == stage && selection.admits(row.state.effective_pin())
            })
            .map(move |row| {
                let key = BlockerKey::from(&row.blocker);
                placed(
                    &row.state,
                    row.view(config, clock, place)
                        .map(move |message| IdlePauseMessage::Blocker(key.clone(), message)),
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
                if selection.admits(self.scheduled_shutdown.state.effective_pin()) =>
            {
                self.readings
                    .scheduled_shutdown()
                    .map(|_| {
                        placed(
                            &self.scheduled_shutdown.state,
                            self.scheduled_shutdown
                                .view(config, clock, self.row_input(place))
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
            .chain(blockers)
            .chain(hibernate_rows)
            .chain(shutdown)
            .collect()
    }

    fn hibernate_rows_view<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        selection: RowSelection,
        placed: &impl Fn(&IndicatorState, Element<'node, IdlePauseMessage>) -> Placed,
    ) -> Vec<Placed> {
        let system_delay = match self.readings.system_delay_shown() {
            SystemDelayShown::Shown { .. }
                if selection.admits(self.system_hibernate_delay.state.effective_pin()) =>
            {
                vec![placed(
                    &self.system_hibernate_delay.state,
                    self.system_hibernate_delay
                        .view(config, clock, self.row_input(place))
                        .map(IdlePauseMessage::SystemHibernateDelay),
                )]
            }
            SystemDelayShown::Shown { .. } | SystemDelayShown::Hidden => Vec::new(),
        };
        let failure = match self.readings.delay_failure_shown() {
            DelayFailureShown::Shown(_)
                if selection.admits(self.hibernate_delay_failure.state.effective_pin()) =>
            {
                vec![placed(
                    &self.hibernate_delay_failure.state,
                    self.hibernate_delay_failure
                        .view(config, clock, self.row_input(place))
                        .map(IdlePauseMessage::HibernateDelayFailure),
                )]
            }
            DelayFailureShown::Shown(_) | DelayFailureShown::Hidden => Vec::new(),
        };
        system_delay.into_iter().chain(failure).collect()
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, IdlePauseMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            RowSelection::Listed,
            IndicatorState::menu_item,
        )
    }

    pub(super) fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        selection: RowSelection,
        placed: impl Fn(&IndicatorState, Element<'node, IdlePauseMessage>) -> Placed,
    ) -> Vec<Placed> {
        let timeline = selection
            .admits(self.timeline.state.effective_pin())
            .then(|| {
                placed(
                    &self.timeline.state,
                    self.timeline
                        .view(config, clock, self.row_input(place))
                        .map(IdlePauseMessage::Timeline),
                )
            });
        timeline
            .into_iter()
            .chain(IdleAction::ALL.into_iter().flat_map(|stage| {
                self.stage_rows_view(config, clock, stage, place, selection, &placed)
            }))
            .collect()
    }
}

impl IdlePauseGroups {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IDLE_CHAIN_TITLE)
    }

    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let readings = &self.readings;
        let row_input = self.row_input(NodePlace::PanelItem);
        if let Some(stage) = IdleAction::ALL
            .into_iter()
            .find(|stage| *row == self.timer_row(*stage).name())
        {
            return Some(
                self.timer_row(stage)
                    .gestures(config, row_input)
                    .hover_card(readings.pause_sections(stage, clock)),
            );
        }
        if let Some(blocker_row) = self
            .blocker_rows
            .iter()
            .find(|blocker_row| *row == blocker_row.name())
        {
            return Some(
                blocker_row
                    .gestures(config, NodePlace::PanelItem)
                    .hover_card(blocker_row.sections(readings)),
            );
        }
        match row {
            name if *name == self.timeline.name() => Some(
                self.timeline
                    .gestures(config, row_input)
                    .hover_card(readings.timeline_sections(config, clock)),
            ),
            name if *name == self.standby.name() => Some(
                self.standby
                    .gestures(config, row_input)
                    .hover_card(Vec::new()),
            ),
            name if *name == self.system_hibernate_delay.name() => Some(
                self.system_hibernate_delay
                    .gestures(config, row_input)
                    .hover_card(readings.pause_sections(IdleAction::Hibernate, clock)),
            ),
            name if *name == self.hibernate_delay_failure.name() => Some(
                self.hibernate_delay_failure
                    .gestures(config, row_input)
                    .hover_card(readings.pause_sections(IdleAction::Hibernate, clock)),
            ),
            name if *name == self.scheduled_shutdown.name() => Some(
                self.scheduled_shutdown
                    .gestures(config, row_input)
                    .hover_card(readings.pause_sections(IdleAction::PowerOff, clock)),
            ),
            _ => None,
        }
    }
}
