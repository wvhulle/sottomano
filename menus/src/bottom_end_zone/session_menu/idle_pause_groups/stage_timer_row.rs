use std::{borrow::Cow, rc::Rc};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::{engaged_looks::status_glyph, menu_row_metrics::menu_metrics},
};
use sottomano_system_readings::login_session_presence::idle_session_actions::IdleAction;
use sottomano_toml_config::Config;

use super::pause_blocker_indicators::pause_title;
use crate::{
    bottom_end_zone::session_menu::idle_pause_groups::IdleReadings,
    group_indicators::{
        node_tree::{
            CardedNode, GestureResponse, IndicatorState, NodeAction, NodeGesture, NodeGestures,
            NodePlace, NodeStateMessage, PanelItem, PanelNode, PlacedReading,
        },
        slider_control::{ControlMessage, SliderShownIndicator},
    },
};

pub struct StageTimerRow {
    pub stage: IdleAction,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum StageTimerMessage {
    Control(ControlMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for StageTimerMessage {
    fn from(message: NodeStateMessage) -> Self {
        StageTimerMessage::State(message)
    }
}

impl StageTimerRow {}

impl PanelNode for StageTimerRow {
    type Message = StageTimerMessage;
    type Input<'input> = PlacedReading<'input, IdleReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, IdleReadings>,
    ) -> Element<'node, StageTimerMessage> {
        let control = &input.reading.pause(self.stage).timer.control;
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |engagement| {
                            status_glyph(
                                control.effective_icon(),
                                control.shown_status_look().engaged_as(engagement),
                                config.theme.font.icon_size_px,
                            )
                        })
                        .value(control.menu_view(config).map(StageTimerMessage::Control))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(
                control
                    .view(
                        config,
                        SliderShownIndicator {
                            face: control.indicator_face(),
                            readout: control.indicator_readout(config.calendar.locale),
                        },
                    )
                    .map(StageTimerMessage::Control),
            )
            .view(&self.state, config),
            NodePlace::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: PlacedReading<'node, IdleReadings>,
    ) -> NodeGestures<'node, StageTimerMessage> {
        let does = input
            .reading
            .pause(self.stage)
            .timer
            .control
            .expanding_slider
            .press_actions()
            .into_iter()
            .find(|press_action| press_action.gesture == MouseGesture::Scroll)
            .map_or_else(Cow::default, |press_action| press_action.does);
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::Scroll,
                does,
                response: GestureResponse::Scrolls(Rc::new(|delta| {
                    StageTimerMessage::Control(ControlMessage::Scroll(delta))
                })),
            }],
        }
    }

    fn update(
        &mut self,
        message: StageTimerMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<StageTimerMessage> {
        match message {
            StageTimerMessage::State(message) => self.state.update(message),
            StageTimerMessage::Control(_) => NodeAction::None,
        }
    }
}

impl CardedNode for StageTimerRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(pause_title(self.stage))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: Self::Input<'node>,
    ) -> HoverCard {
        self.gestures(config, input)
            .hover_card(input.reading.pause_sections(self.stage, clock))
    }
}
