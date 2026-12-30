use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use gamepad_steer_proxy::compositor_custody::ControllerCustody;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, PowerGlyph, Presence,
        PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::Section,
    indicator_keys::controller_indicators::ControllerIndicatorKey,
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_toml_config::Config;

use super::{
    ControllerGroup, ControllerIndicatorMessage, ControllerInput, custody_switch_position,
};
pub struct CompositorDriving {
    pub state: ChildState,
    pub sections: BTreeMap<CompositorDrivingSection, SectionNode<CompositorDriving>>,
    pub press_states: PressStates<CompositorDriving, SwitchPosition>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompositorDrivingSection {
    Compositor,
    HandedOver,
}

impl Default for CompositorDriving {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    CompositorDrivingSection::Compositor,
                    SectionNode {
                        title: ControllerCustody::Compositor.note().title,
                        presence: |_node: &CompositorDriving, input| match input.custody() {
                            ControllerCustody::Compositor => Presence::Listed,
                            ControllerCustody::HandedOver => Presence::Unlisted,
                        },
                        draw: |_node, _input, _config, _clock| {
                            Section::from(ControllerCustody::Compositor.note())
                        },
                    },
                ),
                (
                    CompositorDrivingSection::HandedOver,
                    SectionNode {
                        title: ControllerCustody::HandedOver.note().title,
                        presence: |_node: &CompositorDriving, input| match input.custody() {
                            ControllerCustody::Compositor => Presence::Unlisted,
                            ControllerCustody::HandedOver => Presence::Listed,
                        },
                        draw: |_node, _input, _config, _clock| {
                            Section::from(ControllerCustody::HandedOver.note())
                        },
                    },
                ),
            ]),
            press_states: PressStates::<CompositorDriving, SwitchPosition>::switched(
                |_node, input| PressOffer::Offered(custody_switch_position(input.custody())),
                SwitchPressTexts {
                    turns_on: ControllerCustody::HandedOver.switch_action(),
                    turns_off: ControllerCustody::Compositor.switch_action(),
                },
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: ControllerIndicatorMessage::ToggleCompositorDriving,
                },
            ),
        }
    }
}

impl Display for CompositorDriving {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ControllerIndicatorKey::CompositorDriving.fmt(formatter)
    }
}

impl Index<CompositorDrivingSection> for CompositorDriving {
    type Output = SectionNode<CompositorDriving>;

    fn index(&self, section: CompositorDrivingSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CompositorDriving {
    type ChildKey = CompositorDrivingSection;
    type Child = SectionNode<CompositorDriving>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ControllerInput<'parent>;
    type Message = ControllerIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CompositorDrivingSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ControllerGroup> for CompositorDriving {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::AppWindow(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ControllerIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            StatusLook::from(custody_switch_position(input.custody())),
            config.theme.font.icon_size_px,
        )
    }
    fn value<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ControllerIndicatorMessage> {
        ControlledValue::Uncontrolled(
            PowerGlyph::Switch(custody_switch_position(input.custody())).view(config),
        )
    }
    fn pinned_view<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, ControllerIndicatorMessage> {
        self.icon(input, config, clock)
    }

    fn gestures<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, ControllerIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
