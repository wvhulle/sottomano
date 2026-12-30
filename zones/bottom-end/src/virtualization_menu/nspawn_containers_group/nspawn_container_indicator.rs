use std::{
    borrow::Cow,
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    net::IpAddr,
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, IndicatorNode, NodeGestures, PressStates, SectionNode, panel_node::PanelNode,
    },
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
        value_cells::{LabeledValue, ValueCell},
    },
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    container_runtime_facts::{ContainerMemoryUse, ContainerStartTime},
    nspawn_containers::machined_nspawn_containers::NspawnContainer,
    systemd_units_journal::unit_active_state::UnitActivity,
};
use sottomano_toml_config::Config;

use super::{NspawnContainersGroup, NspawnReadings};
use crate::virtualization_menu::guest_power::power_switched;

pub(super) const CONTAINER_SWITCH_FACE: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("Container"),
    presses: SwitchPresses {
        turning_on: "start the container",
        turning_off: "stop the container",
    },
};

fn preferred_address(ip_addresses: &[IpAddr]) -> Option<&IpAddr> {
    ip_addresses
        .iter()
        .find(|ip_address| ip_address.is_ipv4())
        .or_else(|| ip_addresses.first())
}

#[derive(Debug, Clone, Copy)]
pub struct NspawnSwitchPressed;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NspawnContainerSection {
    Container,
}

pub struct NspawnContainerIndicator {
    pub state: ChildState,
    pub container: NspawnContainer,
    pub sections: BTreeMap<NspawnContainerSection, SectionNode<NspawnContainerIndicator>>,
    pub press_states: PressStates<NspawnContainerIndicator, UnitActivity>,
}

impl NspawnContainerIndicator {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::ShippingContainer(Weight::Regular).into()
    }

    pub(crate) fn listed_sections()
    -> BTreeMap<NspawnContainerSection, SectionNode<NspawnContainerIndicator>> {
        BTreeMap::from([(
            NspawnContainerSection::Container,
            SectionNode::<NspawnContainerIndicator>::listed(
                "Container",
                |node, input, _config, clock| {
                    input.readout.titled_section("Container", |_readout| {
                        SectionBody::from(dictionary_table(node.entries(input, clock)))
                    })
                },
            ),
        )])
    }

    pub(crate) fn listed_presses() -> PressStates<NspawnContainerIndicator, UnitActivity> {
        PressStates::<NspawnContainerIndicator, UnitActivity>::unit_switched(
            |node, input| input.switches.press_offer(&node.container.machine_name),
            CONTAINER_SWITCH_FACE.presses,
            |_node, activity, _input, _config| unit_switch_response(activity, NspawnSwitchPressed),
        )
    }
}

impl From<NspawnContainer> for NspawnContainerIndicator {
    fn from(container: NspawnContainer) -> Self {
        Self {
            state: ChildState::default(),
            container,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl NspawnContainerIndicator {
    fn shown_activity(&self, readings: &NspawnReadings) -> UnitActivity {
        readings
            .switches
            .activity(&self.container.machine_name)
            .unwrap_or(self.container.activity)
    }

    fn look(&self, readings: &NspawnReadings) -> StatusLook {
        match self.shown_activity(readings) {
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

    fn label(&self, readings: &NspawnReadings) -> Option<String> {
        match self.shown_activity(readings) {
            UnitActivity::Running => self
                .container
                .registered_machine()
                .and_then(|registered_machine| preferred_address(&registered_machine.ip_addresses))
                .map(ToString::to_string),
            activity => Some(activity_text(activity).to_owned()),
        }
    }

    fn entries(&self, readings: &NspawnReadings, clock: Clock) -> Vec<LabeledValue> {
        let mut detail_entries = vec![LabeledValue::new(
            "State",
            activity_text(self.shown_activity(readings)),
        )];
        if !self.container.unit_name.is_empty() {
            detail_entries.push(LabeledValue::new("Unit", self.container.unit_name.clone()));
        }
        if let Some(registered_machine) = self.container.registered_machine() {
            detail_entries.extend(
                registered_machine
                    .ip_addresses
                    .iter()
                    .map(|ip_address| LabeledValue::new("Address", ip_address.to_string())),
            );
            if let ContainerStartTime::StartedAt(started_at) = registered_machine.started_at {
                match clock.wall.duration_since(started_at) {
                    Ok(uptime) => {
                        detail_entries
                            .push(LabeledValue::new("Uptime", ValueCell::duration(uptime)));
                    }
                    Err(clock_skew) => tracing::debug!(
                        unit = %self.container.unit_name,
                        error = %clock_skew,
                        "nspawn container start time lies ahead"
                    ),
                }
            }
            if let ContainerMemoryUse::Measured(memory_in_use) = registered_machine.memory_in_use {
                detail_entries.push(LabeledValue::new("Memory use", memory_in_use.to_string()));
            }
            detail_entries.push(LabeledValue::new(
                "Leader PID",
                registered_machine.leader_pid.to_string(),
            ));
            if !registered_machine.root_directory.as_os_str().is_empty() {
                detail_entries.push(LabeledValue::new(
                    "Root",
                    registered_machine.root_directory.display().to_string(),
                ));
            }
        }
        detail_entries
    }
}

impl Display for NspawnContainerIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.container.machine_name)
    }
}

impl Index<NspawnContainerSection> for NspawnContainerIndicator {
    type Output = SectionNode<NspawnContainerIndicator>;

    fn index(&self, section: NspawnContainerSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for NspawnContainerIndicator {
    type ChildKey = NspawnContainerSection;
    type Child = SectionNode<NspawnContainerIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent NspawnReadings;
    type Message = NspawnSwitchPressed;

    fn child_keys(&self) -> impl Iterator<Item = NspawnContainerSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<NspawnContainersGroup> for NspawnContainerIndicator {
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
        input: &'node NspawnReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NspawnSwitchPressed> {
        status_glyph(
            self.node_glyph(),
            self.look(input),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: &'node NspawnReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NspawnSwitchPressed> {
        let label: Element<'node, NspawnSwitchPressed> = match self.label(input) {
            Some(text) if !text.is_empty() => panel_text(&config.theme.font, text).into(),
            Some(_) | None => Space::new().into(),
        };
        power_switched(
            config,
            label,
            self.press_states.offered(self, input, config).power_glyph(),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: &'node NspawnReadings,
        config: &'node Config,
    ) -> NodeGestures<'node, NspawnSwitchPressed> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
