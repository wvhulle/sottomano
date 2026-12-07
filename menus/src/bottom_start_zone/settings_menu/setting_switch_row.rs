use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    value_controls::SwitchResponse,
};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::Phosphor,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
    },
};
use sottomano_toml_config::Config;

use crate::group_indicators::{
    indicator_controls::indicator_toggle_switch,
    node_tree::{
        CardedNode, GestureResponse, IndicatorState, NodeAction, NodeGesture, NodeGestures,
        NodePlace, NodeStateMessage, PanelItem, PanelNode,
    },
    toggle_control::{SwitchPosition, SwitchPresses},
};

pub struct SettingSwitchRow<Setting> {
    pub name: &'static str,
    pub glyph: fn(Setting) -> Phosphor,
    pub presses: SwitchPresses,
    pub state: IndicatorState,
}

#[derive(Clone, Copy)]
pub struct SwitchRowInput<Setting> {
    pub setting: Setting,
    pub place: NodePlace,
}

#[derive(Debug, Clone)]
pub enum SwitchRowMessage {
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for SwitchRowMessage {
    fn from(message: NodeStateMessage) -> Self {
        SwitchRowMessage::State(message)
    }
}

impl<Setting: Copy + Into<SwitchPosition>> SettingSwitchRow<Setting> {
    pub fn icon_view<'node>(
        &self,
        config: &Config,
        input: SwitchRowInput<Setting>,
    ) -> Element<'node, SwitchRowMessage> {
        let position: SwitchPosition = input.setting.into();
        status_glyph(
            (self.glyph)(input.setting).into(),
            position.into(),
            config.theme.font.icon_size_px,
        )
    }

    pub fn value_view<'node>(
        &self,
        config: &Config,
        input: SwitchRowInput<Setting>,
    ) -> Element<'node, SwitchRowMessage> {
        indicator_toggle_switch(config, input.setting.into(), SwitchResponse::Pressable)
    }
}

impl<Setting: Copy + Into<SwitchPosition>> PanelNode for SettingSwitchRow<Setting> {
    type Message = SwitchRowMessage;
    type Input<'input>
        = SwitchRowInput<Setting>
    where
        Self: 'input;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: SwitchRowInput<Setting>,
    ) -> Element<'node, SwitchRowMessage> {
        let position: SwitchPosition = input.setting.into();
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name)
                        .icon(glyph_looks(
                            (self.glyph)(input.setting).into(),
                            position.into(),
                            config.theme.font.icon_size_px,
                        ))
                        .value(self.value_view(config, input))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, input))
                .value(self.value_view(config, input))
                .pressed_by(self.gestures(config, input))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: SwitchRowInput<Setting>,
    ) -> NodeGestures<'node, SwitchRowMessage> {
        let position: SwitchPosition = input.setting.into();
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(match position {
                    SwitchPosition::On => self.presses.turning_off,
                    SwitchPosition::Off => self.presses.turning_on,
                }),
                response: GestureResponse::Switches {
                    position,
                    message: SwitchRowMessage::Pressed,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: SwitchRowMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<SwitchRowMessage> {
        match message {
            SwitchRowMessage::Pressed => NodeAction::None,
            SwitchRowMessage::State(message) => self.state.update(message),
        }
    }
}

impl<Setting: Copy + Into<SwitchPosition>> CardedNode for SettingSwitchRow<Setting> {
    fn name(&self) -> NodeName {
        NodeName::fixed(self.name)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::Input<'node>,
    ) -> HoverCard {
        self.gestures(config, input).hover_card(Vec::new())
    }
}
