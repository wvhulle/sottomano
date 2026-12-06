use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::Weight,
    hover_cards::hover_card_body::Section,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_toml_config::Config;

use crate::group_indicators::{
    node_tree::{
        GestureResponse, IndicatorState, NodeAction, NodeGesture, NodeGestures, NodePlace,
        NodeStateMessage, PanelItem, PanelNode, Presence,
    },
    toggle_control::SwitchPosition,
    unit_switch::{ServiceReadiness, UnitSwitch, UnitSwitchMessage},
};

#[derive(Clone, Copy)]
pub struct ServerSwitchInput {
    pub readiness: ServiceReadiness,
    pub place: NodePlace,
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
    pub fn name(&self) -> NodeName {
        NodeName::Named(self.switch.face.name.clone())
    }

    pub fn presence(&self) -> Presence {
        match self.switch.activity() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    pub fn sections(&self, readiness: ServiceReadiness) -> Vec<Section> {
        self.switch.hover_card(readiness)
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
        input: ServerSwitchInput,
    ) -> Element<'node, ServerSwitchMessage> {
        self.gestures(config, input).power_glyph().view(config)
    }
}

impl PanelNode for ServerSwitchRow {
    type Message = ServerSwitchMessage;
    type Input<'input> = ServerSwitchInput;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: ServerSwitchInput,
    ) -> Element<'node, ServerSwitchMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config, input.readiness))
                        .value(self.value_view(config, input))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, input.readiness))
                .value(self.value_view(config, input))
                .pressed_by(self.gestures(config, input))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _input: ServerSwitchInput,
    ) -> NodeGestures<'node, ServerSwitchMessage> {
        let Some(activity) = self.switch.activity() else {
            return NodeGestures::default();
        };
        let position = SwitchPosition::from(activity);
        let presses = self.switch.face.presses;
        NodeGestures(vec![NodeGesture {
            gesture: MouseGesture::LeftClick,
            does: Cow::Borrowed(match position {
                SwitchPosition::On => presses.turning_off,
                SwitchPosition::Off => presses.turning_on,
            }),
            response: GestureResponse::Switches {
                position,
                message: ServerSwitchMessage::Pressed,
            },
        }])
    }

    fn update(
        &mut self,
        message: ServerSwitchMessage,
        _config: &Config,
        clock: Clock,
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
            ServerSwitchMessage::State(message) => self.state.update(message).into(),
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<ServerSwitchMessage> {
        self.switch
            .own_bus_subscription()
            .map(ServerSwitchMessage::Switch)
    }
}
