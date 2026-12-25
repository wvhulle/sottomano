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
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::StatusLook,
    },
};
use sottomano_toml_config::Config;

use super::SettingOrigin;
use crate::group_indicators::{
    indicator_controls::indicator_toggle_switch,
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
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
pub struct SwitchRowFromParent<Setting> {
    pub setting: Setting,
    pub origin: SettingOrigin<Setting>,
}

#[derive(Debug, Clone)]
pub enum SwitchRowMessage {
    Pressed,
    ResetToTheme,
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
        input: SwitchRowFromParent<Setting>,
    ) -> Element<'node, SwitchRowMessage> {
        let position: SwitchPosition = input.setting.into();
        status_glyph(
            (self.glyph)(input.setting).into(),
            StatusLook::from(position),
            config.theme.font.icon_size_px,
        )
    }

    pub fn value_view<'node>(
        &self,
        config: &Config,
        input: SwitchRowFromParent<Setting>,
    ) -> Element<'node, SwitchRowMessage> {
        indicator_toggle_switch(config, input.setting.into(), SwitchResponse::Pressable)
    }
}

impl<Setting: Copy + Into<SwitchPosition>> PanelNode for SettingSwitchRow<Setting> {
    type Message = SwitchRowMessage;
    type FromParent<'parent>
        = SwitchRowFromParent<Setting>
    where
        Self: 'parent;
    type ParentState<'parent>
        = &'parent GroupState
    where
        Self: 'parent;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: SwitchRowFromParent<Setting>,
        parent_state: &'node GroupState,
    ) -> Element<'node, SwitchRowMessage> {
        let position: SwitchPosition = from_parent.setting.into();
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name)
                        .icon(glyph_looks(
                            (self.glyph)(from_parent.setting).into(),
                            StatusLook::from(position),
                            config.theme.font.icon_size_px,
                        ))
                        .value(self.value_view(config, from_parent))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, from_parent))
                .value(self.value_view(config, from_parent))
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: SwitchRowFromParent<Setting>,
    ) -> NodeGestures<'node, SwitchRowMessage> {
        let position: SwitchPosition = input.setting.into();
        NodeGestures {
            gestures: [NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(match position {
                    SwitchPosition::On => self.presses.turning_off,
                    SwitchPosition::Off => self.presses.turning_on,
                }),
                response: GestureResponse::Switches {
                    position,
                    message: SwitchRowMessage::Pressed,
                },
            }]
            .into_iter()
            .chain(input.origin.reset_gestures(SwitchRowMessage::ResetToTheme))
            .collect(),
        }
    }

    fn update(
        &mut self,
        message: SwitchRowMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: &GroupState,
    ) -> NodeAction<SwitchRowMessage> {
        match message {
            SwitchRowMessage::Pressed | SwitchRowMessage::ResetToTheme => NodeAction::None,
            SwitchRowMessage::State(message) => self.state.update(message, parent_state),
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
        input: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, input)
            .hover_card(input.origin.sections(|theme_setting| {
                let theme_position: SwitchPosition = theme_setting.into();
                match theme_position {
                    SwitchPosition::On => "on".to_owned(),
                    SwitchPosition::Off => "off".to_owned(),
                }
            }))
    }
}
