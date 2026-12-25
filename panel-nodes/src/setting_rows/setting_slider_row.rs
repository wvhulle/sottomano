use std::{borrow::Cow, rc::Rc};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
    },
};
use sottomano_toml_config::Config;

use super::SettingOrigin;
use crate::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    slider_control::{Action as SliderAction, ControlMessage, SliderControl, SliderShownIndicator},
};

pub struct SettingSliderRow {
    pub slider: SliderControl,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum SliderRowMessage {
    Control(ControlMessage),
    ResetToTheme,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for SliderRowMessage {
    fn from(message: NodeStateMessage) -> Self {
        SliderRowMessage::State(message)
    }
}

impl SettingSliderRow {
    #[must_use]
    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, SliderRowMessage> {
        status_glyph(
            self.slider.effective_icon(),
            self.slider.shown_status_look(config),
            config.theme.font.icon_size_px,
        )
    }

    pub fn value_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, SliderRowMessage> {
        self.slider
            .view(
                config,
                SliderShownIndicator {
                    face: self.slider.indicator_face(config),
                    readout: self.slider.indicator_readout(config.calendar.locale),
                },
            )
            .map(SliderRowMessage::Control)
    }
}

impl PanelNode for SettingSliderRow {
    type Message = SliderRowMessage;
    type FromParent<'parent> = SettingOrigin<f32>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SliderRowMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            self.slider.effective_icon(),
                            self.slider.shown_status_look(config),
                            config.theme.font.icon_size_px,
                        ))
                        .value(self.slider.menu_view(config).map(SliderRowMessage::Control))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(self.value_view(config)).view(&self.state, parent_state, config)
            }
            DrawPlacement::Handle(_) => self.icon_view(config),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, SliderRowMessage> {
        NodeGestures {
            gestures: [NodeGesture {
                gesture: MouseGesture::Scroll,
                does: Cow::Borrowed("adjust the value"),
                response: GestureResponse::Scrolls(Rc::new(|delta| {
                    SliderRowMessage::Control(ControlMessage::Scroll(delta))
                })),
            }]
            .into_iter()
            .chain(from_parent.reset_gestures(SliderRowMessage::ResetToTheme))
            .collect(),
        }
    }

    fn update(
        &mut self,
        message: SliderRowMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SliderRowMessage> {
        match message {
            SliderRowMessage::Control(control) => match self.slider.update(control) {
                SliderAction::None
                | SliderAction::Opened
                | SliderAction::Commit(_)
                | SliderAction::Adjust(_)
                | SliderAction::Right => NodeAction::None,
            },
            SliderRowMessage::ResetToTheme => NodeAction::None,
            SliderRowMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for SettingSliderRow {
    fn name(&self) -> NodeName {
        NodeName::Named(self.slider.name.clone())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card(
            self.slider
                .readout_hover_card(config, clock)
                .into_iter()
                .chain(from_parent.sections(|theme_value| {
                    (self.slider.readout)(theme_value, config.calendar.locale)
                })),
        )
    }
}
