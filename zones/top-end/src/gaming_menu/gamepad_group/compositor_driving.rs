use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{
        Caption, Section, SectionBadge, SectionBody, SectionContent,
        hover_card_source_delivery::HoverCard,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_toml_config::Config;

use super::{ControllerCustody, ControllerRowFromParent, GamepadReadings};

pub(super) const COMPOSITOR_DRIVING_NAME: &str = "Compositor control";

impl GamepadReadings {
    pub(super) fn compositor_driving_section(&self, slot: usize) -> Section {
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
        Section {
            title: note_title,
            badge: SectionBadge::ShellBuilt,
            body: SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph(note_body.into()),
            },
        }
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
    type FromParent<'parent> = ControllerRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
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

        let custody = from_parent
            .readings
            .controller_custody(from_parent.gamepad.slot);
        let look = StatusLook::from(SwitchPosition::from(custody));
        let gestures = self.gestures(config, from_parent);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => {
                let power_glyph = gestures.power_glyph().view(config);
                gestures
                    .menu_row(MenuRow::new(
                        MenuRowContent::new(self.name().to_string())
                            .icon(move |engagement| icon_view(config, look.engaged_as(engagement)))
                            .value(power_glyph)
                            .toggles(self.state.toggles(config, parent_state)),
                    ))
                    .view(layout, menu_metrics(config))
            }
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, look))
                .pressed_by(gestures)
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, CompositorDrivingMessage> {
        let custody = from_parent
            .readings
            .controller_custody(from_parent.gamepad.slot);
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
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CompositorDrivingMessage> {
        match message {
            CompositorDrivingMessage::State(message) => self.state.update(message, parent_state),
            CompositorDrivingMessage::Toggle => NodeAction::None,
        }
    }
}

impl CardedNode for CompositorDrivingRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(COMPOSITOR_DRIVING_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = [from_parent
            .readings
            .compositor_driving_section(from_parent.gamepad.slot)];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
