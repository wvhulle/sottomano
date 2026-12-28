use std::{
    collections::{BTreeMap, HashMap},
    fmt::{self, Display, Formatter},
    ops::Index,
    rc::Rc,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{Element, Subscription, mouse::ScrollDelta};
use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::readout_view,
    node_tree::{
        CardOffer, ChildEvent, ChildNodes, DrawPlacement, GestureResponse, GroupHeadline,
        GroupState, HeadlineValue, IndicatorNode, KeyedChildEvent, NodeAction, NodeOpening,
        NodeStateMessage, PressStates,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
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
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::monitor_indicators::MonitorIndicatorKey,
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
    output_details::OutputFacts,
};

mod auto_brightness;
mod backlight;
mod backlight_sliders;
mod output_details;

pub struct MonitorGroup {
    pub readings: MonitorReadings,
    pub indicators: ChildNodes<MonitorGroup>,
    pub press_states: PressStates<MonitorGroup, ()>,
    pub state: GroupState,
}

#[derive(Clone, Copy)]
pub struct MonitorInput<'parent> {
    pub readings: &'parent MonitorReadings,
    pub outputs: OutputFacts<'parent>,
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
        &self.indicators[key]
    }
}

impl PanelNode for MonitorGroup {
    type ChildKey = MonitorIndicatorKey;
    type Child = dyn IndicatorNode<MonitorGroup>;
    type ChildMessage = MonitorIndicatorMessage;
    type ChildInput<'parent> = MonitorInput<'parent>;
    type Message = MonitorMessage;

    fn child_keys(&self) -> impl Iterator<Item = MonitorIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for MonitorGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Monitor.title())
    }
}

impl Default for MonitorGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Monitor));
        Self {
            readings: MonitorReadings::default(),
            indicators: ChildNodes::default().quiet(
                &state,
                MonitorIndicatorKey::AutoBrightness,
                AutoBrightnessSwitch::default(),
            ),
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
    fn input<'node>(&'node self, outputs: OutputFacts<'node>) -> MonitorInput<'node> {
        MonitorInput {
            readings: &self.readings,
            outputs,
            group_state: &self.state,
        }
    }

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

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        outputs: &'node HashMap<String, OutputInfo>,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, MonitorMessage>> {
        self.indicators.menu_rows(
            self.input(OutputFacts::Reported(outputs)),
            &self.state,
            config,
            clock,
            layout,
        )
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        outputs: &'node HashMap<String, OutputInfo>,
    ) -> Element<'node, MonitorMessage> {
        let input = self.input(OutputFacts::Reported(outputs));
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Lightbulb(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: self.headline_value(config),
                gestures: self.press_states.offered(self, input, config),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        outputs: &HashMap<String, OutputInfo>,
    ) -> CardOffer {
        let input = self.input(OutputFacts::Reported(outputs));
        match self.indicators.named_card(row, input, config, clock) {
            CardOffer::Card(indicator_card) => CardOffer::Card(indicator_card),
            CardOffer::NoCard => CardOffer::Card(
                self.press_states.offered(self, input, config).hover_card(
                    self.readings
                        .sliders
                        .keys()
                        .map(|serial| known_backlight_section(serial, input)),
                ),
            ),
        }
    }

    fn synced(&mut self, config: &Config, clock: Clock) -> NodeAction<MonitorMessage> {
        self.readings.sync_sliders();
        let sliders = &self.readings.sliders;
        self.indicators.entries.retain(|key, _entry| match key {
            MonitorIndicatorKey::Backlight { serial } => sliders.contains_key(serial),
            MonitorIndicatorKey::AutoBrightness => true,
        });
        sliders.keys().for_each(|serial| {
            self.indicators.renew_toasting(
                &self.state,
                MonitorIndicatorKey::Backlight {
                    serial: serial.clone(),
                },
                AlertWatch::Watched,
                BacklightSlider::new(serial.clone()),
            );
        });
        let input = MonitorInput {
            readings: &self.readings,
            outputs: OutputFacts::OutsideView,
            group_state: &self.state,
        };
        self.indicators
            .all_readings_changed(input, &self.state, config, clock)
    }

    pub fn update(
        &mut self,
        message: MonitorMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MonitorMessage> {
        match message {
            MonitorMessage::Backlights(delivery) => {
                self.readings.backlights.receive(delivery, clock);
                self.synced(config, clock)
            }
            MonitorMessage::BacklightsReread(reread_backlights) => {
                self.readings
                    .backlights
                    .apply_command(CommandOutcome::Reread {
                        reread_outcome: Ok(reread_backlights),
                    });
                self.synced(config, clock)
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
                    outputs: OutputFacts::OutsideView,
                    group_state: &self.state,
                };
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            MonitorMessage::State(message) => {
                self.readings.session_bus.adopt(&message);
                self.readings.system_bus.adopt(&message);
                let changed = self.indicators.state_changed(message, &mut self.state);
                if self.state.opening() == NodeOpening::Closed {
                    self.readings.close_sliders();
                }
                changed
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<MonitorMessage> {
        Subscription::batch([
            self.readings
                .system_bus
                .subscription(|system_bus| source_subscription(BacklightsSource { system_bus }))
                .map(MonitorMessage::Backlights),
            self.indicators
                .subscription(self.input(OutputFacts::OutsideView), &self.state, config),
        ])
    }
}
