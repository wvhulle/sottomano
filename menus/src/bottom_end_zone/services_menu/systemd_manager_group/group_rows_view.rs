use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_surfaces::{background_runtime::clock::Clock, indicator_group_identity::NodeName};
use sottomano_toml_config::Config;

use super::{SystemdManagerGroup, SystemdManagerMessage};
use crate::{
    bottom_end_zone::services_menu::row_shown,
    group_indicators::node_tree::{IndicatorState, NodeCard, NodePlace, PanelNode},
};

impl SystemdManagerGroup {
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, SystemdManagerMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            IndicatorState::menu_item,
        )
    }

    pub(super) fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        placed: impl Fn(&IndicatorState, Element<'node, SystemdManagerMessage>) -> Placed,
    ) -> Vec<Placed> {
        [
            row_shown(
                place,
                self.boot_duration.presence(&self.boot),
                self.boot_duration.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.boot_duration.state,
                    self.boot_duration
                        .view(config, clock, self.input(place))
                        .map(SystemdManagerMessage::BootDuration),
                )
            }),
            row_shown(
                place,
                self.startup_units.presence(&self.boot),
                self.startup_units.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.startup_units.state,
                    self.startup_units
                        .view(config, clock, self.input(place))
                        .map(SystemdManagerMessage::StartupUnits),
                )
            }),
            row_shown(
                place,
                self.slow_system_jobs.presence(),
                self.slow_system_jobs.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.slow_system_jobs.state,
                    self.slow_system_jobs
                        .view(config, clock, place)
                        .map(SystemdManagerMessage::SlowSystemJobs),
                )
            }),
            row_shown(
                place,
                self.slow_user_jobs.presence(),
                self.slow_user_jobs.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.slow_user_jobs.state,
                    self.slow_user_jobs
                        .view(config, clock, place)
                        .map(SystemdManagerMessage::SlowUserJobs),
                )
            }),
            row_shown(
                place,
                self.failed_system.presence(),
                self.failed_system.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.failed_system.state,
                    self.failed_system
                        .view(config, clock, place)
                        .map(SystemdManagerMessage::FailedSystem),
                )
            }),
            row_shown(
                place,
                self.failed_user.presence(),
                self.failed_user.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.failed_user.state,
                    self.failed_user
                        .view(config, clock, place)
                        .map(SystemdManagerMessage::FailedUser),
                )
            }),
            row_shown(
                place,
                self.last_shutdown.presence(),
                self.last_shutdown.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.last_shutdown.state,
                    self.last_shutdown
                        .view(config, clock, place)
                        .map(SystemdManagerMessage::LastShutdown),
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config) -> NodeCard {
        match row {
            name if *name == self.boot_duration.name() => NodeCard::described(
                self.boot_duration.sections(&self.boot),
                &self
                    .boot_duration
                    .gestures(config, self.input(NodePlace::PanelItem)),
            ),
            name if *name == self.startup_units.name() => NodeCard::described(
                self.startup_units.sections(&self.boot),
                &self
                    .startup_units
                    .gestures(config, self.input(NodePlace::PanelItem)),
            ),
            name if *name == self.slow_system_jobs.name() => NodeCard::described(
                self.slow_system_jobs.sections(),
                &self.slow_system_jobs.gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.slow_user_jobs.name() => NodeCard::described(
                self.slow_user_jobs.sections(),
                &self.slow_user_jobs.gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.failed_system.name() => NodeCard::described(
                self.failed_system.sections(),
                &self.failed_system.gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.failed_user.name() => NodeCard::described(
                self.failed_user.sections(),
                &self.failed_user.gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.last_shutdown.name() => NodeCard::described(
                self.last_shutdown.sections(),
                &self.last_shutdown.gestures(config, NodePlace::PanelItem),
            ),
            _ => NodeCard::default(),
        }
    }
}
