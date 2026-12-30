use std::{
    borrow::Cow,
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures, Presence,
        PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
    process_usage_cells::approximate_memory_text,
    toggle_control::SwitchPresses,
    unit_switch::{UnitSwitchFace, activity_text, unit_switch_response},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_commands::{
    microvm_guests::press_guest_power_button, sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    container_run_state::ContainerRunState, microvm_guests::power_button_socket,
    systemd_units_journal::unit_active_state::UnitActivity,
};
use sottomano_toml_config::Config;

use super::{
    MicrovmGuestsGroup, MicrovmReadings,
    microvm_guest_record::{ManagedGuest, MicrovmRecord, guest_entries},
};
use crate::virtualization_menu::guest_power::{power_change_task, power_switched};

pub(super) const MICROVM_SWITCH_FACE: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("microvm.nix guest"),
    presses: SwitchPresses {
        turning_on: "start the microVM",
        turning_off: "stop the microVM",
    },
};

#[derive(Debug, Clone)]
pub enum MicrovmGuestMessage {
    SwitchPressed,
    PowerButtonPressed,
    PowerRefused(GuestPowerError),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MicrovmGuestSection {
    Machine,
    Status,
}

pub struct MicrovmGuestIndicator {
    pub state: ChildState,
    pub record: MicrovmRecord,
    pub sections: BTreeMap<MicrovmGuestSection, SectionNode<MicrovmGuestIndicator>>,
    pub unit_presses: PressStates<MicrovmGuestIndicator, UnitActivity>,
    pub button_presses: PressStates<MicrovmGuestIndicator, ()>,
}

impl MicrovmGuestIndicator {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Lightning(Weight::Regular).into()
    }

    pub(crate) fn listed_sections()
    -> BTreeMap<MicrovmGuestSection, SectionNode<MicrovmGuestIndicator>> {
        BTreeMap::from([
            (
                MicrovmGuestSection::Machine,
                SectionNode {
                    title: "Machine",
                    presence: |node: &MicrovmGuestIndicator, _input| match node
                        .record
                        .running_guest()
                    {
                        Some(_) => Presence::Listed,
                        None => Presence::Unlisted,
                    },
                    draw: |node, input, _config, clock| {
                        let entries = node
                            .record
                            .running_guest()
                            .map(|machine| guest_entries(machine, clock))
                            .unwrap_or_default();
                        input.detail.titled_section("Machine", |_detail| {
                            SectionBody::from(dictionary_table(entries))
                        })
                    },
                },
            ),
            (
                MicrovmGuestSection::Status,
                SectionNode {
                    title: "Status",
                    presence: |node: &MicrovmGuestIndicator, _input| match node
                        .record
                        .running_guest()
                    {
                        Some(_) => Presence::Unlisted,
                        None => Presence::Listed,
                    },
                    draw: |node, input, _config, _clock| match &node.record {
                        MicrovmRecord::Unit { unit, .. } => {
                            input.units.titled_section("Status", |_units| {
                                SectionBody::from(dictionary_table([
                                    LabeledValue::new(
                                        "State",
                                        activity_text(node.unit_activity(input)),
                                    ),
                                    LabeledValue::new("Unit", unit.unit_name.clone()),
                                ]))
                            })
                        }
                        MicrovmRecord::Guest(_) | MicrovmRecord::Listed(_) => {
                            input.listings.titled_section("Status", |_listings| {
                                SectionBody::from(dictionary_table([LabeledValue::new(
                                    "State",
                                    ContainerRunState::Running.label(),
                                )]))
                            })
                        }
                    },
                },
            ),
        ])
    }

    pub(crate) fn listed_unit_presses() -> PressStates<MicrovmGuestIndicator, UnitActivity> {
        PressStates::<MicrovmGuestIndicator, UnitActivity>::unit_switched(
            |node, input| input.switches.press_offer(&node.record.name()),
            MICROVM_SWITCH_FACE.presses,
            |_node, activity, _input, _config| {
                unit_switch_response(activity, MicrovmGuestMessage::SwitchPressed)
            },
        )
    }

    pub(crate) fn listed_button_presses() -> PressStates<MicrovmGuestIndicator, ()> {
        PressStates {
            current: |node: &MicrovmGuestIndicator, _input| match &node.record {
                MicrovmRecord::Guest(machine) if power_button_socket(machine).is_some() => {
                    PressOffer::Offered(())
                }
                MicrovmRecord::Unit { .. } | MicrovmRecord::Guest(_) | MicrovmRecord::Listed(_) => {
                    PressOffer::Unoffered
                }
            },
            presses: BTreeMap::from([(
                (),
                vec![PressNode {
                    gesture: MouseGesture::LeftClick,
                    does: "press the guest's power button",
                    respond: |_node, (), _input, _config| {
                        GestureResponse::Stops(MicrovmGuestMessage::PowerButtonPressed)
                    },
                }],
            )]),
        }
    }
}

impl From<MicrovmRecord> for MicrovmGuestIndicator {
    fn from(record: MicrovmRecord) -> Self {
        Self {
            state: ChildState::default(),
            record,
            sections: Self::listed_sections(),
            unit_presses: Self::listed_unit_presses(),
            button_presses: Self::listed_button_presses(),
        }
    }
}

impl MicrovmGuestIndicator {
    fn unit_activity(&self, readings: &MicrovmReadings) -> UnitActivity {
        readings
            .switches
            .activity(&self.record.name())
            .unwrap_or(UnitActivity::Stopped)
    }

    fn look(&self, readings: &MicrovmReadings) -> StatusLook {
        match &self.record {
            MicrovmRecord::Unit {
                managed_guest: ManagedGuest::NotRunning,
                ..
            } => match self.unit_activity(readings) {
                UnitActivity::Running => StatusLook::default(),
                UnitActivity::Starting | UnitActivity::Stopping => StatusLook {
                    activity: Activity::Pending,
                    ..StatusLook::default()
                },
                UnitActivity::Stopped => StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
            },
            MicrovmRecord::Listed(_) => ContainerRunState::Running.into(),
            MicrovmRecord::Unit { .. } | MicrovmRecord::Guest(_) => StatusLook::default(),
        }
    }

    fn label(&self, readings: &MicrovmReadings) -> String {
        match &self.record {
            MicrovmRecord::Unit {
                managed_guest: ManagedGuest::Running(machine),
                ..
            }
            | MicrovmRecord::Guest(machine) => approximate_memory_text(machine.memory_in_use),
            MicrovmRecord::Unit {
                managed_guest: ManagedGuest::NotRunning,
                ..
            } => activity_text(self.unit_activity(readings)).to_owned(),
            MicrovmRecord::Listed(_) => ContainerRunState::Running.label().to_owned(),
        }
    }
}

impl Display for MicrovmGuestIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.record.name())
    }
}

impl Index<MicrovmGuestSection> for MicrovmGuestIndicator {
    type Output = SectionNode<MicrovmGuestIndicator>;

    fn index(&self, section: MicrovmGuestSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for MicrovmGuestIndicator {
    type ChildKey = MicrovmGuestSection;
    type Child = SectionNode<MicrovmGuestIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent MicrovmReadings;
    type Message = MicrovmGuestMessage;

    fn child_keys(&self) -> impl Iterator<Item = MicrovmGuestSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MicrovmGuestsGroup> for MicrovmGuestIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        input: &'node MicrovmReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, MicrovmGuestMessage> {
        status_glyph(
            self.node_glyph(),
            self.look(input),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: &'node MicrovmReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, MicrovmGuestMessage> {
        power_switched(
            config,
            panel_text(&config.theme.font, self.label(input)).into(),
            self.gestures(input, config).power_glyph(),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: &'node MicrovmReadings,
        config: &'node Config,
    ) -> NodeGestures<'node, MicrovmGuestMessage> {
        let unit = self.unit_presses.offered(self, input, config);
        let button = self.button_presses.offered(self, input, config);
        NodeGestures {
            gestures: unit.gestures.into_iter().chain(button.gestures).collect(),
        }
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.unit_presses
            .press_actions()
            .into_iter()
            .chain(self.button_presses.press_actions())
            .collect()
    }

    fn update(
        &mut self,
        message: MicrovmGuestMessage,
        _input: &MicrovmReadings,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<MicrovmGuestMessage>> {
        match message {
            MicrovmGuestMessage::PowerButtonPressed => {
                let MicrovmRecord::Guest(machine) = &self.record else {
                    return NodeAction::None;
                };
                let Some(api_socket) = power_button_socket(machine).cloned() else {
                    return NodeAction::None;
                };
                let hypervisor = machine.hypervisor;
                NodeAction::Run(power_change_task(
                    async move { press_guest_power_button(hypervisor, &api_socket).await },
                    |refusal| ChildEvent::Node(MicrovmGuestMessage::PowerRefused(refusal)),
                ))
            }
            MicrovmGuestMessage::PowerRefused(refusal) => {
                tracing::warn!(error = %refusal, "microvm power button refused");
                NodeAction::None
            }
            MicrovmGuestMessage::SwitchPressed => NodeAction::None,
        }
    }
}
