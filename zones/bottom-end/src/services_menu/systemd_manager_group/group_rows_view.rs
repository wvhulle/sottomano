use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, IndicatorState, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_key::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::Config;

use super::{SystemdManagerGroup, SystemdManagerMessage};
use crate::services_menu::{
    row_shown,
    systemd_manager_group::{BootDuration, StartupUnits},
};

impl SystemdManagerGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, SystemdManagerMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::IndicatorRow(layout),
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    pub(super) fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        placed: impl Fn(&IndicatorState, Element<'node, SystemdManagerMessage>) -> Placed,
    ) -> Vec<Placed> {
        [
            row_shown(
                place,
                BootDuration::presence(&self.boot),
                self.boot_duration.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.boot_duration.state,
                    self.boot_duration
                        .view(config, clock, place, &self.boot, &self.state)
                        .map(SystemdManagerMessage::BootDuration),
                )
            }),
            row_shown(
                place,
                StartupUnits::presence(&self.boot),
                self.startup_units.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.startup_units.state,
                    self.startup_units
                        .view(config, clock, place, &self.boot, &self.state)
                        .map(SystemdManagerMessage::StartupUnits),
                )
            }),
            row_shown(
                place,
                self.slow_system_jobs.presence(),
                self.slow_system_jobs
                    .state
                    .indicator
                    .effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.slow_system_jobs.state.indicator,
                    self.slow_system_jobs
                        .view(config, clock, place, (), &self.state)
                        .map(SystemdManagerMessage::SlowSystemJobs),
                )
            }),
            row_shown(
                place,
                self.slow_user_jobs.presence(),
                self.slow_user_jobs
                    .state
                    .indicator
                    .effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.slow_user_jobs.state.indicator,
                    self.slow_user_jobs
                        .view(config, clock, place, (), &self.state)
                        .map(SystemdManagerMessage::SlowUserJobs),
                )
            }),
            row_shown(
                place,
                self.failed_system.presence(),
                self.failed_system
                    .state
                    .indicator
                    .effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.failed_system.state.indicator,
                    self.failed_system
                        .view(config, clock, place, (), &self.state)
                        .map(SystemdManagerMessage::FailedSystem),
                )
            }),
            row_shown(
                place,
                self.failed_user.presence(),
                self.failed_user.state.indicator.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.failed_user.state.indicator,
                    self.failed_user
                        .view(config, clock, place, (), &self.state)
                        .map(SystemdManagerMessage::FailedUser),
                )
            }),
            row_shown(
                place,
                self.last_shutdown.presence(),
                self.last_shutdown.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.last_shutdown.state,
                    self.last_shutdown
                        .view(config, clock, place, (), &self.state)
                        .map(SystemdManagerMessage::LastShutdown),
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

impl SystemdManagerGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::SystemdManager.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        match row {
            name if *name == self.boot_duration.name() => {
                Some(
                    self.boot_duration
                        .hover_card(config, clock, &self.boot, &self.state),
                )
            }
            name if *name == self.startup_units.name() => {
                Some(
                    self.startup_units
                        .hover_card(config, clock, &self.boot, &self.state),
                )
            }
            name if *name == self.slow_system_jobs.name() => Some(
                self.slow_system_jobs
                    .hover_card(config, clock, (), &self.state),
            ),
            name if *name == self.slow_user_jobs.name() => {
                Some(
                    self.slow_user_jobs
                        .hover_card(config, clock, (), &self.state),
                )
            }
            name if *name == self.failed_system.name() => {
                Some(
                    self.failed_system
                        .hover_card(config, clock, (), &self.state),
                )
            }
            name if *name == self.failed_user.name() => {
                Some(self.failed_user.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.last_shutdown.name() => {
                Some(
                    self.last_shutdown
                        .hover_card(config, clock, (), &self.state),
                )
            }
            _ => None,
        }
    }
}
