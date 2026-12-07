use std::borrow::Cow;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::Phosphor,
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    container_run_state::RunChange,
    system_protocol_clients::dbus_desktop_buses::{OnBus, ScopeBus},
    systemd_units_journal::{
        ScopedSystemdUnit,
        unit_active_state::{UnitActiveState, UnitActivity, UnitChangeFailure, UnitControl},
    },
};

use crate::group_indicators::{
    node_tree::{BusLink, NodeStateMessage},
    subscribed_snapshot::{CommandOutcome, SubscribedSnapshot},
    toggle_control::{IconToggle, SwitchPosition, SwitchPresses},
};

#[must_use]
pub(crate) fn activity_text(activity: UnitActivity) -> &'static str {
    match activity {
        UnitActivity::Running => "running",
        UnitActivity::Starting => "starting",
        UnitActivity::Stopping => "stopping",
        UnitActivity::Stopped => "stopped",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceReadiness {
    Serving,
    NotYetServing,
}

#[derive(Clone)]
pub struct UnitSwitchFace {
    pub name: Cow<'static, str>,
    pub icon: Phosphor,
    pub presses: SwitchPresses,
}

impl UnitSwitchFace {
    fn toggle_in(&self, switch_position: SwitchPosition) -> IconToggle {
        IconToggle::new(self.name.clone(), self.icon, switch_position, self.presses)
    }
}

impl From<UnitActivity> for SwitchPosition {
    fn from(activity: UnitActivity) -> Self {
        match activity.press_change() {
            RunChange::Start => SwitchPosition::Off,
            RunChange::Stop => SwitchPosition::On,
        }
    }
}

#[derive(Clone)]
pub struct UnitSwitchIndicator {
    toggle: IconToggle,
    activity: UnitActivity,
}

impl UnitSwitchIndicator {
    pub(crate) fn shown_status_look(&self) -> StatusLook {
        match self.activity {
            UnitActivity::Running => StatusLook::default(),
            UnitActivity::Starting | UnitActivity::Stopping => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
            UnitActivity::Stopped => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    fn status_sections(activity: UnitActivity) -> Vec<Section> {
        vec![Section::new(
            "Status",
            dictionary_table([LabeledValue::new("Service", activity_text(activity))]),
        )]
    }
}

pub struct UnitSwitch {
    unit: ScopedSystemdUnit,
    pub(crate) face: UnitSwitchFace,
    active_state: SubscribedSnapshot<UnitActiveState>,
    scope_bus: BusLink<ScopeBus>,
}

#[derive(Debug, Clone, Copy)]
pub enum RecordedActivity {
    Unrecorded,
    Recorded(UnitActivity),
}

#[derive(Debug, Clone)]
pub enum UnitSwitchMessage {
    ActiveState(SnapshotDelivery<UnitActiveState>),
    Requested {
        change: RunChange,
        before: RecordedActivity,
        change_outcome: Result<(), UnitChangeFailure>,
    },
}

impl UnitSwitch {
    pub fn adopt_unit(&mut self, unit: ScopedSystemdUnit) {
        if self.unit != unit {
            self.unit = unit;
            self.active_state = SubscribedSnapshot::default();
        }
    }

    #[must_use]
    pub fn new(
        unit: ScopedSystemdUnit,
        face: UnitSwitchFace,
        scope_bus: BusLink<ScopeBus>,
    ) -> Self {
        Self {
            scope_bus,
            unit,
            face,
            active_state: SubscribedSnapshot::default(),
        }
    }

    pub fn adopt_buses(&mut self, message: &NodeStateMessage) {
        self.scope_bus.adopt_for_scope(self.unit.scope, message);
    }

    #[must_use]
    pub fn activity(&self) -> Option<UnitActivity> {
        self.active_state.get().map(|state| state.activity)
    }

    fn recorded_activity(&self) -> RecordedActivity {
        match self.active_state.get() {
            Some(state) => RecordedActivity::Recorded(state.activity),
            None => RecordedActivity::Unrecorded,
        }
    }

    pub fn subscription(&self) -> Subscription<UnitSwitchMessage> {
        match &self.scope_bus {
            BusLink::Connected(scope_bus) => snapshot_subscription::<UnitActiveState>(OnBus {
                bus: scope_bus.clone(),
                inputs: self.unit.clone(),
            })
            .map(UnitSwitchMessage::ActiveState),
            BusLink::Disconnected => Subscription::none(),
        }
    }

    pub fn update(&mut self, message: UnitSwitchMessage, clock: Clock) -> Task<UnitSwitchMessage> {
        match message {
            UnitSwitchMessage::ActiveState(delivery) => {
                self.active_state.receive(delivery, clock);
                Task::none()
            }
            UnitSwitchMessage::Requested {
                change,
                before,
                change_outcome,
            } => {
                let activity = match change_outcome {
                    Ok(()) => RecordedActivity::Recorded(change.settled_activity()),
                    Err(change_failure) => {
                        tracing::warn!(
                            "systemd: {change:?} {}: {change_failure}",
                            self.unit.unit_name
                        );
                        before
                    }
                };
                if let RecordedActivity::Recorded(activity) = activity {
                    self.active_state.apply_command(CommandOutcome::Applied {
                        expected_snapshot: UnitActiveState { activity },
                    });
                }
                Task::none()
            }
        }
    }

    pub fn press(&mut self) -> Task<UnitSwitchMessage> {
        match self.activity() {
            Some(activity) => self.request(activity.press_change()),
            None => Task::none(),
        }
    }

    pub fn request(&mut self, change: RunChange) -> Task<UnitSwitchMessage> {
        let before = self.recorded_activity();
        self.active_state.apply_command(CommandOutcome::Applied {
            expected_snapshot: UnitActiveState {
                activity: change.pending_activity(),
            },
        });
        let control = UnitControl {
            unit_scope: self.unit.scope,
            unit: self.unit.unit_name.clone(),
        };
        Task::perform(control.apply(change), move |change_outcome| {
            UnitSwitchMessage::Requested {
                change,
                before,
                change_outcome,
            }
        })
    }

    #[must_use]
    pub fn switch_indicator(
        &self,
        service_readiness: ServiceReadiness,
    ) -> Option<UnitSwitchIndicator> {
        let activity = match (self.activity()?, service_readiness) {
            (UnitActivity::Running, ServiceReadiness::NotYetServing) => UnitActivity::Starting,
            (activity, _) => activity,
        };
        Some(UnitSwitchIndicator {
            toggle: self.face.toggle_in(activity.into()),
            activity,
        })
    }

    #[must_use]
    pub fn hover_card(&self, service_readiness: ServiceReadiness) -> Vec<Section> {
        let Some(sample) = self.switch_indicator(service_readiness) else {
            return Vec::new();
        };
        self.active_state
            .hover_card_with(UnitSwitchIndicator::status_sections(sample.activity))
    }
}
