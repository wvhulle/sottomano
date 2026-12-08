use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode, Presence,
    },
    toggle_control::SwitchPosition,
    unit_switch::{ServiceReadiness, UnitSwitch, UnitSwitchMessage},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::Weight,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_toml_config::Config;

#[derive(Clone, Copy)]
pub struct ServerSwitchFromParent {
    pub readiness: ServiceReadiness,
}

pub struct ServerSwitchRow {
    pub switch: UnitSwitch,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum ServerSwitchMessage {
    Switch(UnitSwitchMessage),
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ServerSwitchMessage {
    fn from(message: NodeStateMessage) -> Self {
        ServerSwitchMessage::State(message)
    }
}

impl ServerSwitchRow {
    pub fn presence(&self) -> Presence {
        match self.switch.activity() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        readiness: ServiceReadiness,
    ) -> Element<'node, ServerSwitchMessage> {
        let look = self
            .switch
            .switch_indicator(readiness)
            .map_or_else(StatusLook::default, |indicator| {
                indicator.shown_status_look()
            });
        status_glyph(
            self.switch.face.icon.with_weight(Weight::Regular).into(),
            look,
            config.theme.font.icon_size_px,
        )
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        input: ServerSwitchFromParent,
    ) -> Element<'node, ServerSwitchMessage> {
        self.gestures(config, input).power_glyph().view(config)
    }
}

impl PanelNode for ServerSwitchRow {
    type Message = ServerSwitchMessage;
    type FromParent<'parent> = ServerSwitchFromParent;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ServerSwitchMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config, from_parent.readiness))
                        .value(self.value_view(config, from_parent))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(self.icon_view(config, from_parent.readiness))
                    .value(self.value_view(config, from_parent))
                    .pressed_by(self.gestures(config, from_parent))
                    .view(&self.state, parent_state, config)
            }
            DrawPlacement::Handle(_) => self.value_view(config, from_parent),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, ServerSwitchMessage> {
        let Some(activity) = self.switch.activity() else {
            return NodeGestures::default();
        };
        let position = SwitchPosition::from(activity);
        let presses = self.switch.face.presses;
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(match position {
                    SwitchPosition::On => presses.turning_off,
                    SwitchPosition::Off => presses.turning_on,
                }),
                response: GestureResponse::Switches {
                    position,
                    message: ServerSwitchMessage::Pressed,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: ServerSwitchMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ServerSwitchMessage> {
        match message {
            ServerSwitchMessage::Switch(message) => self
                .switch
                .update(message, clock)
                .map(ServerSwitchMessage::Switch)
                .into(),
            ServerSwitchMessage::Pressed => {
                self.switch.press().map(ServerSwitchMessage::Switch).into()
            }
            ServerSwitchMessage::State(message) => {
                self.switch.adopt_buses(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<ServerSwitchMessage> {
        self.switch.subscription().map(ServerSwitchMessage::Switch)
    }
}

impl CardedNode for ServerSwitchRow {
    fn name(&self) -> NodeName {
        NodeName::Named(self.switch.face.name.clone())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card([self.switch.section(from_parent.readiness)])
    }
}
