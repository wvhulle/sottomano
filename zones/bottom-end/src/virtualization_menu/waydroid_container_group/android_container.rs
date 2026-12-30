use std::{
    borrow::Cow,
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, IndicatorNode, NodeGestures, NodeValue, Presence, PressStates, SectionNode,
        panel_node::PanelNode, press_states::PressOffer,
    },
    process_usage_cells::approximate_memory_text,
    toggle_control::SwitchPresses,
    unit_switch::{UnitSwitchFace, unit_switch_response},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::combined_section,
        value_cells::LabeledValue,
    },
    indicator_keys::waydroid_indicators::WaydroidKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    container_run_state::ContainerRunState, container_runtime_facts::ContainerMemoryUse,
    systemd_units_journal::unit_active_state::UnitActivity, waydroid_container::WaydroidReadout,
};
use sottomano_toml_config::Config;

use super::{
    WAYDROID_CONTAINER_UNIT, WaydroidContainerGroup, WaydroidIndicatorMessage, WaydroidReadings,
};
use crate::virtualization_menu::guest_power::power_switched;

pub(super) const CONTAINER_SWITCH_FACE: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("Android container"),
    presses: SwitchPresses {
        turning_on: "start the Android container",
        turning_off: "stop the Android container",
    },
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AndroidContainerSection {
    Status,
}

pub struct AndroidContainer {
    pub state: ChildState,
    pub sections: BTreeMap<AndroidContainerSection, SectionNode<AndroidContainer>>,
    pub press_states: PressStates<AndroidContainer, UnitActivity>,
}

impl Default for AndroidContainer {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                AndroidContainerSection::Status,
                SectionNode {
                    title: "Status",
                    presence: |_node: &AndroidContainer, input| match input.shown_state() {
                        Some(_) => Presence::Listed,
                        None => Presence::Unlisted,
                    },
                    draw: |_node, input, _config, _clock| {
                        combined_section(
                            "Status",
                            &input.listing,
                            &input.detail,
                            |_listing, detail| {
                                let state_entries = [
                                    LabeledValue::new(
                                        "State",
                                        detail.state.container_run_state().label(),
                                    ),
                                    LabeledValue::new("Unit", WAYDROID_CONTAINER_UNIT),
                                ];
                                let memory_entry = match detail.memory_in_use {
                                    ContainerMemoryUse::Measured(memory_in_use) => {
                                        vec![LabeledValue::new(
                                            "Memory use",
                                            approximate_memory_text(memory_in_use),
                                        )]
                                    }
                                    ContainerMemoryUse::Unaccounted => Vec::new(),
                                };
                                SectionBody::from(dictionary_table(
                                    state_entries.into_iter().chain(memory_entry),
                                ))
                            },
                        )
                    },
                },
            )]),
            press_states: PressStates::<AndroidContainer, UnitActivity>::unit_switched(
                |_node, input| match input.container_switch.activity() {
                    Some(activity) => PressOffer::Offered(activity),
                    None => PressOffer::Unoffered,
                },
                CONTAINER_SWITCH_FACE.presses,
                |_node, activity, _input, _config| {
                    unit_switch_response(activity, WaydroidIndicatorMessage::ContainerPressed)
                },
            ),
        }
    }
}

impl Display for AndroidContainer {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(WaydroidKey::Container.title())
    }
}

impl Index<AndroidContainerSection> for AndroidContainer {
    type Output = SectionNode<AndroidContainer>;

    fn index(&self, section: AndroidContainerSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AndroidContainer {
    type ChildKey = AndroidContainerSection;
    type Child = SectionNode<AndroidContainer>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent WaydroidReadings;
    type Message = WaydroidIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = AndroidContainerSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WaydroidContainerGroup> for AndroidContainer {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Package(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: &'node WaydroidReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, WaydroidIndicatorMessage> {
        let look = match input.shown_state() {
            Some(state) => state.container_run_state().into(),
            None => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        };
        status_glyph(self.node_glyph(), look, config.theme.font.icon_size_px)
    }

    fn value<'node>(
        &'node self,
        input: &'node WaydroidReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, WaydroidIndicatorMessage> {
        let label = NodeValue::from(&input.listing).view(config, |listing| {
            let text = match input.detail.get() {
                Some(WaydroidReadout {
                    memory_in_use: ContainerMemoryUse::Measured(memory_in_use),
                    state,
                }) if state.container_run_state() == ContainerRunState::Running => {
                    approximate_memory_text(*memory_in_use)
                }
                Some(readout) => readout.state.container_run_state().label().to_owned(),
                None => listing.state.container_run_state().label().to_owned(),
            };
            panel_text(&config.theme.font, text).into()
        });
        power_switched(
            config,
            label,
            self.press_states.offered(self, input, config).power_glyph(),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: &'node WaydroidReadings,
        config: &'node Config,
    ) -> NodeGestures<'node, WaydroidIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
