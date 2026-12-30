use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
    value_controls::{TogglePosition, radio_mark},
};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, PressNode, PressOffer,
        PressStates, SectionNode, panel_node::PanelNode,
    },
    setting_indicators::SettingMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    edge_resting_form::EdgeRestingForm,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_toml_config::{Config, screen_edges::Position};

use super::{ScreenEdgeGroup, ScreenEdgeInput};

const fn resting_form_glyph(resting_form: EdgeRestingForm) -> Phosphor {
    match resting_form {
        EdgeRestingForm::Shown => Phosphor::Eye(Weight::Regular),
        EdgeRestingForm::Compact => Phosphor::CornersIn(Weight::Regular),
        EdgeRestingForm::Hidden => Phosphor::EyeSlash(Weight::Regular),
    }
}

const fn resting_form_picking(resting_form: EdgeRestingForm) -> &'static str {
    match resting_form {
        EdgeRestingForm::Shown => "keep this layer shown at all times",
        EdgeRestingForm::Compact => "shrink this layer until the pointer or a finger reaches it",
        EdgeRestingForm::Hidden => {
            "hide this layer until the pointer or a finger reaches its screen edge"
        }
    }
}

pub struct RestingFormChoice {
    pub state: ChildState,
    pub title: &'static str,
    pub edge: Position,
    pub resting_form: EdgeRestingForm,
    pub sections: BTreeMap<Infallible, SectionNode<RestingFormChoice>>,
    pub press_states: PressStates<RestingFormChoice, ()>,
}

impl RestingFormChoice {
    #[must_use]
    pub fn new(title: &'static str, edge: Position, resting_form: EdgeRestingForm) -> Self {
        Self {
            state: ChildState::default(),
            title,
            edge,
            resting_form,
            sections: BTreeMap::new(),
            press_states: PressStates {
                current: |node: &RestingFormChoice, input| match node.toggle_position(input) {
                    TogglePosition::On => PressOffer::Unoffered,
                    TogglePosition::Off => PressOffer::Offered(()),
                },
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::LeftClick,
                        does: resting_form_picking(resting_form),
                        respond: |_node, (), _input, _config| {
                            GestureResponse::Sends(SettingMessage::Pressed)
                        },
                    }],
                )]),
            },
        }
    }

    fn toggle_position(&self, input: ScreenEdgeInput<'_>) -> TogglePosition {
        if input.edge_layers.edge(self.edge).resting_form == self.resting_form {
            TogglePosition::On
        } else {
            TogglePosition::Off
        }
    }

    fn glyph_with_look<'node>(
        &self,
        look: StatusLook,
        config: &Config,
    ) -> Element<'node, SettingMessage> {
        status_glyph(
            resting_form_glyph(self.resting_form).into(),
            look,
            config.theme.font.icon_size_px,
        )
    }
}

impl Display for RestingFormChoice {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.title)
    }
}

impl Index<Infallible> for RestingFormChoice {
    type Output = SectionNode<RestingFormChoice>;

    fn index(&self, section: Infallible) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for RestingFormChoice {
    type ChildKey = Infallible;
    type Child = SectionNode<RestingFormChoice>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ScreenEdgeInput<'parent>;
    type Message = SettingMessage;

    fn child_keys(&self) -> impl Iterator<Item = Infallible> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ScreenEdgeGroup> for RestingFormChoice {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        resting_form_glyph(self.resting_form).into()
    }

    fn icon<'node>(
        &'node self,
        _input: ScreenEdgeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SettingMessage> {
        self.glyph_with_look(StatusLook::default(), config)
    }

    fn value<'node>(
        &'node self,
        input: ScreenEdgeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, SettingMessage> {
        ControlledValue::Uncontrolled(
            radio_mark(
                self.toggle_position(input),
                config.theme.line_widths.outlines_and_dividers,
            )
            .size(config.theme.font.icon_size_px)
            .into(),
        )
    }

    fn pinned_view<'node>(
        &'node self,
        input: ScreenEdgeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SettingMessage> {
        let activity = match self.toggle_position(input) {
            TogglePosition::On => StatusLook::default().activity,
            TogglePosition::Off => Activity::Off,
        };
        self.glyph_with_look(
            StatusLook {
                activity,
                ..StatusLook::default()
            },
            config,
        )
    }

    fn gestures<'node>(
        &'node self,
        input: ScreenEdgeInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, SettingMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
