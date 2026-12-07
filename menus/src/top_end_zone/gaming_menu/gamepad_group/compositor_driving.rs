use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{Section, SectionWidget},
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_toml_config::Config;

use super::{ControllerCustody, ControllerRowInput, GamepadReadings};
use crate::group_indicators::{
    node_tree::{
        GestureResponse, HoverCarded, IndicatorState, NodeAction, NodeCard, NodeGesture,
        NodeGestures, NodePlace, NodeStateMessage, PanelItem, PanelNode,
    },
    toggle_control::SwitchPosition,
};

pub(super) const COMPOSITOR_DRIVING_NAME: &str = "Compositor control";

impl GamepadReadings {
    pub(super) fn compositor_driving_hover_card(&self, slot: usize) -> Vec<Section> {
        let (note_title, note_body) = match self.controller_custody(slot) {
            ControllerCustody::Compositor => (
                "Driving the compositor",
                "Buttons and sticks focus and move windows, whatever window has focus. Turn this \
                 off before playing a game: the controller then belongs to the focused window \
                 again.",
            ),
            ControllerCustody::HandedOver => (
                "Handed to the focused window",
                "Controllers start out belonging to the focused window, so games keep their \
                 input. Turn this on to focus and move windows with this controller; the choice \
                 is remembered for this controller.",
            ),
        };
        vec![Section::new(
            note_title,
            SectionWidget::paragraph(note_body),
        )]
    }
}

pub struct CompositorDrivingRow {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CompositorDrivingMessage {
    Toggle,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CompositorDrivingMessage {
    fn from(message: NodeStateMessage) -> Self {
        CompositorDrivingMessage::State(message)
    }
}

impl CompositorDrivingRow {}

impl PanelNode for CompositorDrivingRow {
    type Message = CompositorDrivingMessage;
    type Input<'input> = ControllerRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: ControllerRowInput<'node>,
    ) -> Element<'node, CompositorDrivingMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: StatusLook,
        ) -> Element<'node, CompositorDrivingMessage> {
            status_glyph(
                IconGlyph::from(Phosphor::AppWindow(Weight::Regular)),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let custody = input.readings.controller_custody(input.gamepad.slot);
        let look = StatusLook::from(SwitchPosition::from(custody));
        let gestures = self.gestures(config, input);
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => {
                let power_glyph = gestures.power_glyph().view(config);
                gestures
                    .menu_row(MenuRow::new(
                        MenuRowContent::new(self.name().to_string())
                            .icon(move |engagement| icon_view(config, look.engaged_as(engagement)))
                            .value(power_glyph)
                            .toggles(self.state.toggles(config)),
                    ))
                    .view(layout, menu_metrics(config))
            }
            NodePlace::PanelItem => PanelItem::new(icon_view(config, look))
                .pressed_by(gestures)
                .view(&self.state, config),
            NodePlace::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: ControllerRowInput<'node>,
    ) -> NodeGestures<'node, CompositorDrivingMessage> {
        let custody = input.readings.controller_custody(input.gamepad.slot);
        let position = SwitchPosition::from(custody);
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: match custody {
                    ControllerCustody::Compositor => "hand this controller to the focused window",
                    ControllerCustody::HandedOver => {
                        "let this controller drive the compositor again"
                    }
                }
                .into(),
                response: GestureResponse::Switches {
                    position,
                    message: CompositorDrivingMessage::Toggle,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: CompositorDrivingMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<CompositorDrivingMessage> {
        match message {
            CompositorDrivingMessage::State(message) => self.state.update(message),
            CompositorDrivingMessage::Toggle => NodeAction::None,
        }
    }
}

impl HoverCarded for CompositorDrivingRow {
    type CardInput<'input> = ControllerRowInput<'input>;

    fn name(&self) -> NodeName {
        NodeName::fixed(COMPOSITOR_DRIVING_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let sections = {
            input
                .readings
                .compositor_driving_hover_card(input.gamepad.slot)
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
