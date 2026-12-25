use std::{borrow::Cow, rc::Rc};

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
    slider_control::{ControlMessage, SliderShownIndicator},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::{engaged_looks::status_glyph, menu_row_metrics::menu_metrics},
};
use sottomano_system_readings::login_session_presence::idle_session_actions::IdleAction;
use sottomano_toml_config::Config;

use super::pause_blocker_indicators::pause_title;
use crate::session_menu::idle_pause_groups::IdleChainState;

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

impl PanelNode for StageTimerRow {
    type Message = StageTimerMessage;
    type FromParent<'parent> = &'parent IdleChainState;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, StageTimerMessage> {
        let control = &from_parent.pauses[self.stage].timer.control;
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => {
                let stage_look =
                    from_parent.stage_look(self.stage, control.shown_status_look(config));
                self.gestures(config, from_parent)
                    .menu_row(MenuRow::new(
                        MenuRowContent::new(self.name().to_string())
                            .icon(move |engagement| {
                                status_glyph(
                                    control.effective_icon(),
                                    stage_look.engaged_as(engagement),
                                    config.theme.font.icon_size_px,
                                )
                            })
                            .value(control.menu_view(config).map(StageTimerMessage::Control))
                            .toggles(self.state.toggles(config, parent_state)),
                    ))
                    .view(layout, menu_metrics(config))
            }
            DrawPlacement::PanelItem => PanelItem::new(
                control
                    .view(
                        config,
                        SliderShownIndicator {
                            face: control.indicator_face(config),
                            readout: control.indicator_readout(config.calendar.locale),
                        },
                    )
                    .map(StageTimerMessage::Control),
            )
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, StageTimerMessage> {
        let does = from_parent.pauses[self.stage]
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
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<StageTimerMessage> {
        match message {
            StageTimerMessage::State(message) => self.state.update(message, parent_state),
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
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(from_parent.pause_sections(self.stage, clock))
    }
}
