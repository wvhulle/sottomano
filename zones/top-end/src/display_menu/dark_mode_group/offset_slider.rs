use std::rc::Rc;

use chrono::TimeDelta;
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
    slider_control::{ControlMessage, SliderControl, SliderShownIndicator},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::weather_icons::WeatherIcon,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::NodeName,
    localized_text::localized_durations::signed_duration_text,
    shell_theme::{engaged_looks::status_glyph, menu_row_metrics::menu_metrics},
};
use sottomano_toml_config::Config;

use super::{OFFSET_MINUTES, OFFSET_STEP_MINUTES};

pub(super) fn new_offset_slider(name: &'static str, icon: WeatherIcon) -> SliderControl {
    SliderControl::new(name, OFFSET_MINUTES, icon)
        .scroll_step(OFFSET_STEP_MINUTES)
        .slider_step(OFFSET_STEP_MINUTES)
        .readout(|minutes, locale| signed_duration_text(minutes_to_time_delta(minutes), locale))
}

pub(super) fn minutes_to_time_delta(minutes: f32) -> TimeDelta {
    TimeDelta::minutes(minutes.round() as i64)
}

pub(super) fn time_delta_to_minutes(offset: TimeDelta) -> f32 {
    offset.num_minutes() as f32
}

pub struct OffsetSlider {
    pub slider: SliderControl,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum OffsetSliderMessage {
    Control(ControlMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for OffsetSliderMessage {
    fn from(message: NodeStateMessage) -> Self {
        OffsetSliderMessage::State(message)
    }
}

impl OffsetSlider {
    fn icon_view<'node>(&self, config: &Config) -> Element<'node, OffsetSliderMessage> {
        status_glyph(
            self.slider.effective_icon(),
            self.slider.shown_status_look(config),
            config.theme.font.icon_size_px,
        )
    }
}

impl PanelNode for OffsetSlider {
    type Message = OffsetSliderMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, OffsetSliderMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, ())
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(
                            self.slider
                                .menu_view(config)
                                .map(OffsetSliderMessage::Control),
                        )
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                self.slider
                    .view(
                        config,
                        SliderShownIndicator {
                            face: self.slider.indicator_face(config),
                            readout: self.slider.indicator_readout(config.calendar.locale),
                        },
                    )
                    .map(OffsetSliderMessage::Control),
            )
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, OffsetSliderMessage> {
        NodeGestures {
            gestures: self
                .slider
                .expanding_slider
                .press_actions()
                .into_iter()
                .filter(|press_action| press_action.gesture == MouseGesture::Scroll)
                .map(|press_action| NodeGesture {
                    gesture: press_action.gesture,
                    does: press_action.does,
                    response: GestureResponse::Scrolls(Rc::new(|delta| {
                        OffsetSliderMessage::Control(ControlMessage::Scroll(delta))
                    })),
                })
                .collect(),
        }
    }

    fn update(
        &mut self,
        message: OffsetSliderMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<OffsetSliderMessage> {
        match message {
            OffsetSliderMessage::Control(control) => {
                self.slider.update(control);
                NodeAction::None
            }
            OffsetSliderMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for OffsetSlider {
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
        self.gestures(config, from_parent)
            .hover_card(self.slider.readout_hover_card(config, clock))
    }
}
