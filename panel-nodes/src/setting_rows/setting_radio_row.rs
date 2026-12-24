use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    value_controls::{TogglePosition, radio_mark},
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
        status_look::{Activity, StatusLook},
    },
};
use sottomano_toml_config::Config;

use crate::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
    NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
};

pub struct SettingRadioRow<Choice> {
    pub choice: Choice,
    pub name: &'static str,
    pub glyph: Phosphor,
    pub picking: &'static str,
    pub state: IndicatorState,
}

#[derive(Clone, Copy)]
pub struct RadioRowFromParent<Choice> {
    pub selected: Choice,
}

#[derive(Debug, Clone)]
pub enum RadioRowMessage {
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for RadioRowMessage {
    fn from(message: NodeStateMessage) -> Self {
        RadioRowMessage::State(message)
    }
}

impl<Choice: Copy + PartialEq> SettingRadioRow<Choice> {
    fn toggle_position(&self, from_parent: RadioRowFromParent<Choice>) -> TogglePosition {
        if self.choice == from_parent.selected {
            TogglePosition::On
        } else {
            TogglePosition::Off
        }
    }

    fn look(&self, from_parent: RadioRowFromParent<Choice>) -> StatusLook {
        match self.toggle_position(from_parent) {
            TogglePosition::On => StatusLook::default(),
            TogglePosition::Off => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }
}

impl<Choice: Copy + PartialEq + 'static> PanelNode for SettingRadioRow<Choice> {
    type Message = RadioRowMessage;
    type FromParent<'parent>
        = RadioRowFromParent<Choice>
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
        from_parent: RadioRowFromParent<Choice>,
        parent_state: &'node GroupState,
    ) -> Element<'node, RadioRowMessage> {
        let icon_size = config.theme.font.icon_size_px;
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name)
                        .icon(glyph_looks(
                            self.glyph.into(),
                            StatusLook::default(),
                            icon_size,
                        ))
                        .value(
                            radio_mark(
                                self.toggle_position(from_parent),
                                config.theme.line_widths.outlines_and_dividers,
                            )
                            .size(icon_size),
                        )
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(status_glyph(
                self.glyph.into(),
                self.look(from_parent),
                icon_size,
            ))
            .pressed_by(self.gestures(config, from_parent))
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => {
                status_glyph(self.glyph.into(), self.look(from_parent), icon_size)
            }
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: RadioRowFromParent<Choice>,
    ) -> NodeGestures<'node, RadioRowMessage> {
        let gestures = match self.toggle_position(from_parent) {
            TogglePosition::On => Vec::new(),
            TogglePosition::Off => vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(self.picking),
                response: GestureResponse::Sends(RadioRowMessage::Pressed),
            }],
        };
        NodeGestures { gestures }
    }

    fn update(
        &mut self,
        message: RadioRowMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: &GroupState,
    ) -> NodeAction<RadioRowMessage> {
        match message {
            RadioRowMessage::Pressed => NodeAction::None,
            RadioRowMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl<Choice: Copy + PartialEq + 'static> CardedNode for SettingRadioRow<Choice> {
    fn name(&self) -> NodeName {
        NodeName::fixed(self.name)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card(Vec::new())
    }
}
