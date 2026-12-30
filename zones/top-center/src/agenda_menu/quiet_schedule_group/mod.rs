use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures,
        NodeStateMessage, group_state_changed, indicator_state_changed, panel_node::PanelNode,
    },
    slider_control::ControlMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, glyph_icons::icon_glyph::IconGlyph,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::quiet_schedule_indicators::QuietScheduleIndicatorKey,
    menu_handles::menu_group_keys::AgendaGroupKey,
};
use sottomano_system_readings::desktop_notifications::quiet_requests::QuietRequest;
use sottomano_toml_config::Config;

use self::{
    clock_slider::{QuietSlider, QuietSliders, ScheduleSlider},
    follow_schedule::FollowSchedule,
    quiet_schedule_rows::adherence_glyph,
    quiet_window::QuietScheduleAdherence,
    sqlite_quiet_hours::QuietHoursSchedule,
};
use crate::agenda_menu::{AgendaInput, AgendaMenu, menu_routing::AgendaMenuMessage};

mod clock_slider;
mod follow_schedule;
mod quiet_phase_timing;
#[cfg(test)]
mod quiet_request_tests;
pub mod quiet_schedule_control;
pub mod quiet_schedule_rows;
pub mod quiet_window;
mod schedule_settings;
mod sqlite_quiet_hours;

#[derive(Debug, Clone)]
pub enum QuietIndicatorMessage {
    FollowSchedulePressed,
    SliderChanged {
        slider: QuietSlider,
        control: ControlMessage,
    },
}

#[derive(Debug, Clone)]
pub enum QuietScheduleMessage {
    ScheduleLoaded(QuietHoursSchedule),
    EdgeDue,
    ToggleQuietNow,
    Requested(QuietRequest),
    SliderChanged {
        slider: QuietSlider,
        control: ControlMessage,
    },
    Indicator(KeyedChildEvent<QuietScheduleIndicatorKey, QuietIndicatorMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct QuietScheduleInput<'parent> {
    pub schedule_adherence: QuietScheduleAdherence,
    pub sliders: &'parent QuietSliders,
}

pub struct QuietScheduleGroup {
    pub indicators: BTreeMap<QuietScheduleIndicatorKey, Box<dyn IndicatorNode<QuietScheduleGroup>>>,
    pub state: GroupState,
}

impl From<KeyedChildEvent<QuietScheduleIndicatorKey, QuietIndicatorMessage>>
    for QuietScheduleMessage
{
    fn from(event: KeyedChildEvent<QuietScheduleIndicatorKey, QuietIndicatorMessage>) -> Self {
        QuietScheduleMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for QuietScheduleMessage {
    fn from(message: NodeStateMessage) -> Self {
        QuietScheduleMessage::State(message)
    }
}

impl Index<QuietScheduleIndicatorKey> for QuietScheduleGroup {
    type Output = dyn IndicatorNode<QuietScheduleGroup>;

    fn index(&self, key: QuietScheduleIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for QuietScheduleGroup {
    type ChildKey = QuietScheduleIndicatorKey;
    type Child = dyn IndicatorNode<QuietScheduleGroup>;
    type ChildMessage = QuietIndicatorMessage;
    type ChildInput<'parent> = QuietScheduleInput<'parent>;
    type Message = QuietScheduleMessage;

    fn child_keys(&self) -> impl Iterator<Item = QuietScheduleIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for QuietScheduleGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::QuietSchedule.title())
    }
}

impl Default for QuietScheduleGroup {
    fn default() -> Self {
        let state = GroupState::default();
        Self {
            indicators: {
                let indicators: [(
                    QuietScheduleIndicatorKey,
                    Box<dyn IndicatorNode<QuietScheduleGroup>>,
                ); 4] = [
                    (
                        QuietScheduleIndicatorKey::FollowSchedule,
                        Box::new(FollowSchedule::default()),
                    ),
                    (
                        QuietScheduleIndicatorKey::QuietFrom,
                        Box::new(ScheduleSlider::from(QuietSlider::Start)),
                    ),
                    (
                        QuietScheduleIndicatorKey::QuietUntil,
                        Box::new(ScheduleSlider::from(QuietSlider::End)),
                    ),
                    (
                        QuietScheduleIndicatorKey::ScreenOff,
                        Box::new(ScheduleSlider::from(QuietSlider::ScreenOff)),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            state,
        }
    }
}

impl GroupNode for QuietScheduleGroup {
    type Parent = AgendaMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: AgendaInput<'node>) -> QuietScheduleInput<'node> {
        QuietScheduleInput {
            schedule_adherence: input.quiet_schedule.schedule_adherence,
            sliders: &input.quiet_schedule.sliders,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        adherence_glyph(QuietScheduleAdherence::Ignored).into()
    }

    fn headline<'node>(
        &'node self,
        input: AgendaInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let icon = IconGlyph::from(input.quiet_schedule.face_icon())
            .view(config.theme.font.icon_size_px, text_color);
        GroupHeadline {
            title: self.to_string(),
            icon,
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn subscription(
        &self,
        _input: AgendaInput<'_>,
        _config: &Config,
    ) -> Subscription<QuietScheduleMessage> {
        Subscription::none()
    }

    fn update(
        &mut self,
        group_key: &AgendaGroupKey,
        message: QuietScheduleMessage,
        _input: AgendaInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<QuietScheduleMessage> {
        match message {
            QuietScheduleMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            QuietScheduleMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            _ => NodeAction::None,
        }
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.state.liveness()
    }
}

impl From<KeyedGroupMessage<AgendaGroupKey, QuietScheduleMessage>> for AgendaMenuMessage {
    fn from(keyed: KeyedGroupMessage<AgendaGroupKey, QuietScheduleMessage>) -> Self {
        AgendaMenuMessage::QuietSchedule(keyed.message)
    }
}

impl TryFrom<AgendaMenuMessage> for QuietScheduleMessage {
    type Error = AgendaMenuMessage;

    fn try_from(message: AgendaMenuMessage) -> Result<Self, AgendaMenuMessage> {
        match message {
            AgendaMenuMessage::QuietSchedule(message) => Ok(message),
            other => Err(other),
        }
    }
}
