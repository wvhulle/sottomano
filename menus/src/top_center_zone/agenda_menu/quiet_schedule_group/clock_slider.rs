use std::rc::Rc;

use chrono::{NaiveTime, TimeDelta, Timelike};
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::weather_icons::WeatherIcon,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::{engaged_looks::status_glyph, menu_row_metrics::menu_metrics},
};
use sottomano_toml_config::Config;

use super::{CLOCK_MINUTES, CLOCK_STEP_MINUTES, sqlite_quiet_hours::ScreenOffWhileQuiet};
use crate::{
    bottom_end_zone::session_menu::idle_pause_groups::idle_notify_ladder::{
        IdleTimeout, position, timeout_at,
    },
    group_indicators::{
        node_tree::{
            CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
            NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
        },
        slider_control::{ControlMessage, SliderControl, SliderShownIndicator},
    },
};

pub(super) fn new_clock_slider(name: &'static str, icon: WeatherIcon) -> SliderControl {
    SliderControl::new(name, CLOCK_MINUTES, icon)
        .scroll_step(CLOCK_STEP_MINUTES)
        .slider_step(CLOCK_STEP_MINUTES)
        .readout(|minutes, _| clock_text(clock_at(minutes)))
        .label(|minutes, _| Some(clock_text(clock_at(minutes))))
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn clock_minutes(time: NaiveTime) -> f32 {
    (time.hour() * 60 + time.minute()) as f32
}

#[allow(clippy::cast_possible_truncation)]
pub(super) fn clock_at(minutes: f32) -> NaiveTime {
    NaiveTime::MIN + TimeDelta::minutes(minutes.round().max(0.0) as i64)
}

pub(super) fn clock_text(time: NaiveTime) -> String {
    time.format("%H:%M").to_string()
}

pub(super) fn screen_off_at(slider_position: f32) -> ScreenOffWhileQuiet {
    match timeout_at(slider_position) {
        IdleTimeout::After(timeout) => ScreenOffWhileQuiet::After(timeout),
        IdleTimeout::Never => ScreenOffWhileQuiet::FollowsIdleTimer,
    }
}

pub(super) fn screen_off_position(screen_off: ScreenOffWhileQuiet) -> f32 {
    match screen_off {
        ScreenOffWhileQuiet::After(timeout) => position(IdleTimeout::After(timeout)),
        ScreenOffWhileQuiet::FollowsIdleTimer => position(IdleTimeout::Never),
    }
}

pub struct ScheduleSlider {
    pub slider: SliderControl,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum ScheduleSliderMessage {
    Control(ControlMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ScheduleSliderMessage {
    fn from(message: NodeStateMessage) -> Self {
        ScheduleSliderMessage::State(message)
    }
}

impl ScheduleSlider {
    fn icon_view<'node>(&self, config: &Config) -> Element<'node, ScheduleSliderMessage> {
        status_glyph(
            self.slider.effective_icon(),
            self.slider.shown_status_look(),
            config.theme.font.icon_size_px,
        )
    }
}

impl PanelNode for ScheduleSlider {
    type Message = ScheduleSliderMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ScheduleSliderMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, ())
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(
                            self.slider
                                .menu_view(config)
                                .map(ScheduleSliderMessage::Control),
                        )
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                self.slider
                    .view(
                        config,
                        SliderShownIndicator {
                            face: self.slider.indicator_face(),
                            readout: self.slider.indicator_readout(config.calendar.locale),
                        },
                    )
                    .map(ScheduleSliderMessage::Control),
            )
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, ScheduleSliderMessage> {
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
                        ScheduleSliderMessage::Control(ControlMessage::Scroll(delta))
                    })),
                })
                .collect(),
        }
    }

    fn update(
        &mut self,
        message: ScheduleSliderMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ScheduleSliderMessage> {
        match message {
            ScheduleSliderMessage::Control(control) => {
                self.slider.update(control);
                NodeAction::None
            }
            ScheduleSliderMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for ScheduleSlider {
    fn name(&self) -> NodeName {
        NodeName::Named(self.slider.name.clone())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(self.slider.readout_hover_card())
    }
}
