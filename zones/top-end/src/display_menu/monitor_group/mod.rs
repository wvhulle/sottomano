use std::{
    collections::{BTreeMap, HashMap},
    fmt::{self, Display, Formatter},
    ops::Index,
    rc::Rc,
};

use corredo::{press_actions::MouseGesture, theming::text_color};
use iced::{Subscription, mouse::ScrollDelta};
use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::readout_view,
    node_tree::{
        CardOffer, ChildEvent, DrawPlacement, GestureResponse, GroupHeadline, GroupNode,
        GroupState, HeadlineValue, IndicatorNode, KeyedChildEvent, KeyedGroupMessage,
        ListedIndicator, NodeAction, NodeOpening, NodeStateMessage, PressStates,
        group_state_changed,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
        toasting_indicator,
    },
    slider_control::ControlMessage,
    toggle_control::ToggleMessage,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::AlertWatch, latest_source_value::CommandOutcome,
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::monitor_indicators::MonitorIndicatorKey,
    menu_handles::menu_group_keys::DisplayGroupKey,
};
use sottomano_system_readings::{
    Source,
    screen_brightness_color::{
        clight_auto_brightness::AutoBrightnessSource,
        clightd_backlight::{Backlight, BacklightsSource},
    },
};
use sottomano_toml_config::Config;

use self::{
    auto_brightness::AutoBrightnessSwitch,
    backlight::{BacklightSlider, known_backlight_section},
    backlight_sliders::MonitorReadings,
};
use crate::display_menu::{DisplayInput, DisplayMenu, menu_routing::DisplayMenuMessage};

mod auto_brightness;
mod backlight;
mod backlight_sliders;
mod output_details;

pub struct MonitorGroup {
    pub readings: MonitorReadings,
    pub indicators: BTreeMap<MonitorIndicatorKey, Box<dyn IndicatorNode<MonitorGroup>>>,
    pub press_states: PressStates<MonitorGroup, ()>,
    pub state: GroupState,
}

#[derive(Clone, Copy)]
pub struct MonitorInput<'parent> {
    pub readings: &'parent MonitorReadings,
    pub outputs: &'parent HashMap<String, OutputInfo>,
    pub group_state: &'parent GroupState,
}

#[derive(Debug, Clone)]
pub enum MonitorIndicatorMessage {
    BacklightControlled {
        serial: String,
        control: ControlMessage,
    },
    AutoBrightness(ToggleMessage<AutoBrightnessSource>),
    AutoBrightnessPressed,
}

#[derive(Debug, Clone)]
pub enum MonitorMessage {
    Backlights(Result<Vec<Backlight>, <BacklightsSource as Source>::SourceError>),
    BacklightsReread(Vec<Backlight>),
    BacklightControlled {
        serial: String,
        control: ControlMessage,
    },
    ScrollAll(ScrollDelta),
    Indicator(KeyedChildEvent<MonitorIndicatorKey, MonitorIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<MonitorIndicatorKey, MonitorIndicatorMessage>> for MonitorMessage {
    fn from(event: KeyedChildEvent<MonitorIndicatorKey, MonitorIndicatorMessage>) -> Self {
        MonitorMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for MonitorMessage {
    fn from(message: NodeStateMessage) -> Self {
        MonitorMessage::State(message)
    }
}

impl Index<MonitorIndicatorKey> for MonitorGroup {
    type Output = dyn IndicatorNode<MonitorGroup>;

    fn index(&self, key: MonitorIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for MonitorGroup {
    type ChildKey = MonitorIndicatorKey;
    type Child = dyn IndicatorNode<MonitorGroup>;
    type ChildMessage = MonitorIndicatorMessage;
    type ChildInput<'parent> = MonitorInput<'parent>;
    type Message = MonitorMessage;

    fn child_keys(&self) -> impl Iterator<Item = MonitorIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for MonitorGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Monitor.title())
    }
}

impl Default for MonitorGroup {
    fn default() -> Self {
        let state = GroupState::default();
        Self {
            readings: MonitorReadings::default(),
            indicators: {
                let indicators: [(MonitorIndicatorKey, Box<dyn IndicatorNode<MonitorGroup>>); 1] =
                    [(
                        MonitorIndicatorKey::AutoBrightness,
                        Box::new(AutoBrightnessSwitch::default()),
                    )];
                BTreeMap::from(indicators)
            },
            press_states: PressStates {
                current: |group, _input| {
                    if group.readings.sliders.is_empty() {
                        PressOffer::Unoffered
                    } else {
                        PressOffer::Offered(())
                    }
                },
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::Scroll,
                        does: "change every backlight",
                        respond: |_group: &MonitorGroup, (), _input, _config| {
                            GestureResponse::Scrolls(Rc::new(MonitorMessage::ScrollAll))
                        },
                    }],
                )]),
            },
            state,
        }
    }
}

impl MonitorGroup {
    fn headline_value<'node>(&self, config: &Config) -> HeadlineValue<'node, MonitorMessage> {
        match self
            .readings
            .sliders
            .values()
            .next()
            .and_then(|first_slider| {
                readout_view(
                    config,
                    &first_slider.indicator_face(config),
                    &first_slider.indicator_readout(config.calendar.locale),
                )
            }) {
            Some(readout) => HeadlineValue::Shown(readout),
            None => HeadlineValue::Absent,
        }
    }

    fn synced(
        &mut self,
        group_key: DisplayGroupKey,
        outputs: &HashMap<String, OutputInfo>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MonitorMessage> {
        self.readings.sync_sliders();
        let sliders = &self.readings.sliders;
        self.indicators.retain(|key, _entry| match key {
            MonitorIndicatorKey::Backlight { serial } => sliders.contains_key(serial),
            MonitorIndicatorKey::AutoBrightness => true,
        });
        sliders.keys().for_each(|serial| {
            Self::renew_indicator(
                &mut self.indicators,
                (
                    MonitorIndicatorKey::Backlight {
                        serial: serial.clone(),
                    },
                    toasting_indicator(AlertWatch::Watched, BacklightSlider::new(serial.clone())),
                ),
                &group_key,
                &self.state,
            );
        });
        let input = MonitorInput {
            readings: &self.readings,
            outputs,
            group_state: &self.state,
        };
        Self::readings_changed(
            &mut self.indicators,
            |_key| true,
            input,
            &group_key,
            config,
            clock,
        )
    }
}

impl GroupNode for MonitorGroup {
    type Parent = DisplayMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                BacklightSlider::discovered_glyph(),
                "Backlight of each monitor",
                BacklightSlider::listed_sections(),
            )
            .pressed(&BacklightSlider::listed_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: DisplayInput<'node>) -> MonitorInput<'node> {
        let outputs = input.outputs;
        MonitorInput {
            readings: &self.readings,
            outputs,
            group_state: &self.state,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Lightbulb(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        input: DisplayInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let input = self.child_input(input);
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: self.headline_value(config),
            gestures: self.press_states.offered(self, input, config),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: DisplayInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> CardOffer {
        let input = self.child_input(input);
        CardOffer::Card(
            self.press_states.offered(self, input, config).hover_card(
                self.readings
                    .sliders
                    .keys()
                    .map(|serial| known_backlight_section(serial, input)),
            ),
        )
    }

    fn update(
        &mut self,
        group_key: &DisplayGroupKey,
        message: MonitorMessage,
        input: DisplayInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MonitorMessage> {
        match message {
            MonitorMessage::Backlights(delivery) => {
                self.readings.backlights.receive(delivery, clock);
                self.synced(*group_key, input.outputs, config, clock)
            }
            MonitorMessage::BacklightsReread(reread_backlights) => {
                self.readings
                    .backlights
                    .apply_command(CommandOutcome::Reread {
                        reread_outcome: Ok(reread_backlights),
                    });
                self.synced(*group_key, input.outputs, config, clock)
            }
            MonitorMessage::ScrollAll(delta) => {
                let serials: Vec<String> = self.readings.sliders.keys().cloned().collect();
                serials
                    .into_iter()
                    .map(|serial| {
                        self.readings.controlled(
                            serial,
                            ControlMessage::Scroll(delta),
                            config.sliders.scroll_step,
                        )
                    })
                    .collect()
            }
            MonitorMessage::BacklightControlled { serial, control }
            | MonitorMessage::Indicator(KeyedChildEvent {
                event:
                    ChildEvent::Node(MonitorIndicatorMessage::BacklightControlled { serial, control }),
                ..
            }) => self
                .readings
                .controlled(serial, control, config.sliders.scroll_step),
            MonitorMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = MonitorInput {
                    readings: &self.readings,
                    outputs: input.outputs,
                    group_state: &self.state,
                };
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    input,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            MonitorMessage::State(message) => {
                self.readings.session_bus.adopt(&message);
                self.readings.system_bus.adopt(&message);
                let changed =
                    group_state_changed(&mut self.indicators, message, group_key, &mut self.state);
                if self.state.opening() == NodeOpening::Closed {
                    self.readings.close_sliders();
                }
                changed
            }
        }
    }

    fn subscription(
        &self,
        input: DisplayInput<'_>,
        config: &Config,
    ) -> Subscription<MonitorMessage> {
        Subscription::batch([
            self.readings
                .system_bus
                .subscription(|system_bus| source_subscription(BacklightsSource { system_bus }))
                .map(MonitorMessage::Backlights),
            self.indicator_subscriptions(self.child_input(input), &self.state, config),
        ])
    }
}

impl From<KeyedGroupMessage<DisplayGroupKey, MonitorMessage>> for DisplayMenuMessage {
    fn from(keyed: KeyedGroupMessage<DisplayGroupKey, MonitorMessage>) -> Self {
        DisplayMenuMessage::Monitor(keyed.message)
    }
}

impl TryFrom<DisplayMenuMessage> for MonitorMessage {
    type Error = DisplayMenuMessage;

    fn try_from(message: DisplayMenuMessage) -> Result<Self, DisplayMenuMessage> {
        match message {
            DisplayMenuMessage::Monitor(message) => Ok(message),
            other => Err(other),
        }
    }
}
