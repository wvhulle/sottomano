use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, NodeAction, NodeGestures, Presence, PressStates,
    SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    shell_theme::{engaged_looks::status_glyph, themed_text::panel_text},
};
use sottomano_system_commands::incus_instances::change_instance_state;
use sottomano_system_readings::incus_instances::DaemonInstance;
use sottomano_toml_config::Config;

use super::{IncusInstancesGroup, incus_instance_record::IncusRecord};
use crate::virtualization_menu::guest_power::{
    GuestPower, GuestPowerMessage, PowerPress, PowerPressText, power_change_task,
    power_press_states, power_switched,
};

const INSTANCE_POWER_PRESSES: &[PowerPressText] = &[
    PowerPressText {
        press: PowerPress::SwitchesOff,
        does: "stop the instance",
    },
    PowerPressText {
        press: PowerPress::SwitchesOn,
        does: "start the instance",
    },
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IncusInstanceSection {
    Instance,
    Error,
}

pub struct IncusInstanceIndicator {
    pub state: ChildState,
    pub record: IncusRecord,
    pub sections: BTreeMap<IncusInstanceSection, SectionNode<IncusInstanceIndicator>>,
    pub press_states: PressStates<IncusInstanceIndicator, PowerPress>,
}

impl IncusInstanceIndicator {
    pub(crate) fn listed_sections()
    -> BTreeMap<IncusInstanceSection, SectionNode<IncusInstanceIndicator>> {
        BTreeMap::from([
            (
                IncusInstanceSection::Instance,
                SectionNode {
                    title: "Instance",
                    presence: |node: &IncusInstanceIndicator, ()| match &node.record {
                        IncusRecord::Detailed { .. } | IncusRecord::Listed { .. } => {
                            Presence::Listed
                        }
                        IncusRecord::Unreadable { .. } => Presence::Unlisted,
                    },
                    draw: |node, (), _config, _clock| node.record.titled_section("Instance"),
                },
            ),
            (
                IncusInstanceSection::Error,
                SectionNode {
                    title: "Error",
                    presence: |node: &IncusInstanceIndicator, ()| match &node.record {
                        IncusRecord::Unreadable { .. } => Presence::Listed,
                        IncusRecord::Detailed { .. } | IncusRecord::Listed { .. } => {
                            Presence::Unlisted
                        }
                    },
                    draw: |node, (), _config, _clock| node.record.titled_section("Error"),
                },
            ),
        ])
    }

    pub(crate) fn listed_presses() -> PressStates<IncusInstanceIndicator, PowerPress> {
        power_press_states(
            INSTANCE_POWER_PRESSES,
            |node: &IncusInstanceIndicator, ()| node.record.power().press_offer(),
            |_node, press, (), _config| press.response(GuestPowerMessage::Pressed),
        )
    }
}

impl From<IncusRecord> for IncusInstanceIndicator {
    fn from(record: IncusRecord) -> Self {
        Self {
            state: ChildState::default(),
            record,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl Display for IncusInstanceIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.record.name())
    }
}

impl Index<IncusInstanceSection> for IncusInstanceIndicator {
    type Output = SectionNode<IncusInstanceIndicator>;

    fn index(&self, section: IncusInstanceSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for IncusInstanceIndicator {
    type ChildKey = IncusInstanceSection;
    type Child = SectionNode<IncusInstanceIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ();
    type Message = GuestPowerMessage;

    fn child_keys(&self) -> impl Iterator<Item = IncusInstanceSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<IncusInstancesGroup> for IncusInstanceIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        self.record.glyph()
    }

    fn icon<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, GuestPowerMessage> {
        status_glyph(
            self.record.glyph(),
            self.record.look(),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: (),
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, GuestPowerMessage> {
        let power_glyph = self.press_states.offered(self, input, config).power_glyph();
        match self.record.label() {
            Some(label) => power_switched(
                config,
                panel_text(&config.theme.font, label).into(),
                power_glyph,
            ),
            None => ControlledValue::Uncontrolled(power_glyph.view(config)),
        }
    }

    fn gestures<'node>(
        &'node self,
        input: (),
        config: &'node Config,
    ) -> NodeGestures<'node, GuestPowerMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn update(
        &mut self,
        message: GuestPowerMessage,
        _input: (),
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<GuestPowerMessage>> {
        match message {
            GuestPowerMessage::Pressed => {
                let (GuestPower::SwitchedOn(run_change) | GuestPower::SwitchedOff(run_change)) =
                    self.record.power()
                else {
                    return NodeAction::None;
                };
                let (IncusRecord::Detailed {
                    instance_daemon,
                    instance: DaemonInstance { listing, .. },
                    ..
                }
                | IncusRecord::Listed {
                    instance_daemon,
                    listing,
                    ..
                }) = &self.record
                else {
                    return NodeAction::None;
                };
                let instance_daemon = *instance_daemon;
                let project_name = listing.project_name.clone();
                let instance_name = listing.instance_name.clone();
                NodeAction::Run(power_change_task(
                    async move {
                        change_instance_state(
                            instance_daemon,
                            &project_name,
                            &instance_name,
                            run_change,
                        )
                        .await
                    },
                    |refusal| ChildEvent::Node(GuestPowerMessage::PowerRefused(refusal)),
                ))
            }
            GuestPowerMessage::PowerRefused(refusal) => {
                tracing::warn!(error = %refusal, "incus instance state change refused");
                NodeAction::None
            }
        }
    }
}
