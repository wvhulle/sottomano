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
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{
        Caption, Section, SectionBody, SectionContent, dictionary_table,
    },
    shell_theme::{engaged_looks::status_glyph, themed_text::panel_text},
};
use sottomano_system_commands::container_power::{start_container, stop_container};
use sottomano_system_readings::container_run_state::RunChange;
use sottomano_toml_config::Config;

use super::engine_containers::{EngineContainer, EngineGuestRecord};
use crate::virtualization_menu::guest_power::{
    GuestPower, GuestPowerMessage, PowerPress, PowerPressText, power_change_task,
    power_press_states, power_switched,
};

const ENGINE_POWER_PRESSES: &[PowerPressText] = &[
    PowerPressText {
        press: PowerPress::SwitchesOff,
        does: "stop the container",
    },
    PowerPressText {
        press: PowerPress::SwitchesOn,
        does: "start the container",
    },
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EngineContainerSection {
    Container,
    Status,
    Error,
    Engine,
}

pub struct EngineContainerIndicator {
    pub state: ChildState,
    pub record: EngineGuestRecord,
    pub sections: BTreeMap<EngineContainerSection, SectionNode<EngineContainerIndicator>>,
    pub press_states: PressStates<EngineContainerIndicator, PowerPress>,
}

impl EngineContainerIndicator {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Package(Weight::Regular).into()
    }

    pub(crate) fn listed_sections()
    -> BTreeMap<EngineContainerSection, SectionNode<EngineContainerIndicator>> {
        BTreeMap::from([
            (
                EngineContainerSection::Container,
                SectionNode {
                    title: "Container",
                    presence: |node: &EngineContainerIndicator, ()| match &node.record {
                        EngineGuestRecord::Container {
                            container: EngineContainer::Running(_) | EngineContainer::Stopped(_),
                            ..
                        } => Presence::Listed,
                        EngineGuestRecord::Container { .. }
                        | EngineGuestRecord::Unreadable { .. } => Presence::Unlisted,
                    },
                    draw: |node, (), _config, clock| {
                        node.record.source().titled_section("Container", || {
                            SectionBody::from(dictionary_table(node.record.entries(clock)))
                        })
                    },
                },
            ),
            (
                EngineContainerSection::Status,
                SectionNode {
                    title: "Status",
                    presence: |node: &EngineContainerIndicator, ()| match &node.record {
                        EngineGuestRecord::Container {
                            container: EngineContainer::Listed(_),
                            ..
                        } => Presence::Listed,
                        EngineGuestRecord::Container { .. }
                        | EngineGuestRecord::Unreadable { .. } => Presence::Unlisted,
                    },
                    draw: |node, (), _config, clock| {
                        node.record.source().titled_section("Status", || {
                            SectionBody::from(dictionary_table(node.record.entries(clock)))
                        })
                    },
                },
            ),
            (
                EngineContainerSection::Error,
                SectionNode {
                    title: "Error",
                    presence: |node: &EngineContainerIndicator, ()| match &node.record {
                        EngineGuestRecord::Unreadable { .. } => Presence::Listed,
                        EngineGuestRecord::Container { .. } => Presence::Unlisted,
                    },
                    draw: |node, (), _config, _clock| match &node.record {
                        EngineGuestRecord::Unreadable {
                            source,
                            failure_text,
                            ..
                        } => source.titled_section("Error", || SectionBody {
                            caption: Caption::Uncaptioned,
                            content: SectionContent::Paragraph(failure_text.clone()),
                        }),
                        EngineGuestRecord::Container { .. } => {
                            Section::note("Error", "the engine answers")
                        }
                    },
                },
            ),
            (
                EngineContainerSection::Engine,
                SectionNode {
                    title: "Engine",
                    presence: |node: &EngineContainerIndicator, ()| match &node.record {
                        EngineGuestRecord::Unreadable { .. } => Presence::Listed,
                        EngineGuestRecord::Container { .. } => Presence::Unlisted,
                    },
                    draw: |node, (), _config, clock| {
                        node.record.source().titled_section("Engine", || {
                            SectionBody::from(dictionary_table(node.record.entries(clock)))
                        })
                    },
                },
            ),
        ])
    }

    pub(crate) fn listed_presses() -> PressStates<EngineContainerIndicator, PowerPress> {
        power_press_states(
            ENGINE_POWER_PRESSES,
            |node: &EngineContainerIndicator, ()| node.record.power().press_offer(),
            |_node, press, (), _config| press.response(GuestPowerMessage::Pressed),
        )
    }
}

impl From<EngineGuestRecord> for EngineContainerIndicator {
    fn from(record: EngineGuestRecord) -> Self {
        Self {
            state: ChildState::default(),
            record,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl Display for EngineContainerIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.record.name())
    }
}

impl Index<EngineContainerSection> for EngineContainerIndicator {
    type Output = SectionNode<EngineContainerIndicator>;

    fn index(&self, section: EngineContainerSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for EngineContainerIndicator {
    type ChildKey = EngineContainerSection;
    type Child = SectionNode<EngineContainerIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ();
    type Message = GuestPowerMessage;

    fn child_keys(&self) -> impl Iterator<Item = EngineContainerSection> {
        self.sections.keys().copied()
    }
}

impl<Group> IndicatorNode<Group> for EngineContainerIndicator
where
    Group: for<'parent> PanelNode<ChildInput<'parent> = (), ChildMessage = GuestPowerMessage>,
{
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
        _input: (),
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, GuestPowerMessage> {
        status_glyph(
            Self::discovered_glyph(),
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
        power_switched(
            config,
            panel_text(&config.theme.font, self.record.label()).into(),
            self.press_states.offered(self, input, config).power_glyph(),
        )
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
                let EngineGuestRecord::Container {
                    engine_api,
                    socket_path,
                    container,
                    ..
                } = &self.record
                else {
                    return NodeAction::None;
                };
                let container_id = match container {
                    EngineContainer::Running(running) => running.id.clone(),
                    EngineContainer::Stopped(stopped) => stopped.id.clone(),
                    EngineContainer::Listed(listed) => listed.id.clone(),
                };
                let engine_api = *engine_api;
                let socket_path = socket_path.clone();
                let (GuestPower::SwitchedOn(change) | GuestPower::SwitchedOff(change)) =
                    self.record.power()
                else {
                    return NodeAction::None;
                };
                NodeAction::Run(power_change_task(
                    async move {
                        match change {
                            RunChange::Start => {
                                start_container(engine_api, &socket_path, &container_id).await
                            }
                            RunChange::Stop => {
                                stop_container(engine_api, &socket_path, &container_id).await
                            }
                        }
                    },
                    |refusal| ChildEvent::Node(GuestPowerMessage::PowerRefused(refusal)),
                ))
            }
            GuestPowerMessage::PowerRefused(refusal) => {
                tracing::warn!(error = %refusal, "container power change refused");
                NodeAction::None
            }
        }
    }
}
