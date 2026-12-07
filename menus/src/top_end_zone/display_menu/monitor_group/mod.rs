use backlight::BacklightInput;
use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::HoverCard;
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::SystemBus;

use crate::group_indicators::node_tree::{BusLink, CardedNode, PlacedReading};
mod auto_brightness;
mod backlight;
mod backlight_sliders;
mod output_details;

use std::{borrow::Cow, collections::HashMap, rc::Rc};

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Space, row},
};
use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
    screen_brightness_color::{
        clight_auto_brightness::AutoBrightness, clightd_backlight::Backlight,
    },
};
use sottomano_toml_config::Config;

use self::{
    auto_brightness::{AutoBrightnessMessage, AutoBrightnessSwitch},
    backlight_sliders::{BacklightSliders, BacklightSlidersMessage},
};
use crate::group_indicators::{
    node_tree::{
        AlertDeclaration, GestureResponse, GroupState, IndicatorState, NodeAction, NodeGesture,
        NodeGestures, NodeOpening, NodePlace, NodeStateMessage, PanelItem, PanelNode, PinState,
    },
    subscribed_snapshot::{CommandOutcome, SubscribedSnapshot},
    toggle_control::ToggleControl,
};

pub struct MonitorGroup {
    pub backlights: SubscribedSnapshot<Vec<Backlight>>,
    pub backlight_sliders: BacklightSliders,
    pub auto_brightness: AutoBrightnessSwitch,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum MonitorMessage {
    Backlights(SnapshotFetch<Vec<Backlight>>),
    BacklightSliders(BacklightSlidersMessage),
    AutoBrightness(AutoBrightnessMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for MonitorMessage {
    fn from(message: NodeStateMessage) -> Self {
        MonitorMessage::State(message)
    }
}

impl Default for MonitorGroup {
    fn default() -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Monitor))
        };
        Self {
            system_bus: BusLink::Disconnected,
            backlights: SubscribedSnapshot::default(),
            backlight_sliders: BacklightSliders::new(state.identity.clone()),
            auto_brightness: AutoBrightnessSwitch {
                session_bus: BusLink::Disconnected,
                toggle: ToggleControl::default(),
                state: IndicatorState::from(state.row_key(NodeName::fixed(AutoBrightness::NAME))),
            },
            state,
        }
    }
}

impl MonitorGroup {
    fn backlight_input<'node>(
        &'node self,
        outputs: &'node HashMap<String, OutputInfo>,
        place: NodePlace,
    ) -> BacklightInput<'node> {
        BacklightInput {
            backlights: &self.backlights,
            outputs,
            place,
        }
    }

    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Monitor.title())
    }

    fn headline_view<'node>(&self, config: &Config) -> Element<'node, MonitorMessage> {
        match self.backlight_sliders.sliders.values().next() {
            Some(first_backlight) => first_backlight.readout_view(config),
            None => Space::new().into(),
        }
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        outputs: &'node HashMap<String, OutputInfo>,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, MonitorMessage>> {
        self.backlight_sliders
            .rows_view(
                config,
                clock,
                self.backlight_input(outputs, NodePlace::MenuRow(layout)),
                layout,
            )
            .into_iter()
            .map(|row| row.map(MonitorMessage::BacklightSliders))
            .chain([self.auto_brightness.state.menu_item(
                self.auto_brightness
                    .view(config, clock, NodePlace::MenuRow(layout))
                    .map(MonitorMessage::AutoBrightness),
            )])
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        outputs: &HashMap<String, OutputInfo>,
    ) -> Option<HoverCard> {
        match self
            .backlight_sliders
            .sliders
            .values()
            .find(|backlight| backlight.name() == *row)
        {
            Some(backlight) => Some(backlight.hover_card(
                config,
                clock,
                self.backlight_input(outputs, NodePlace::PanelItem),
            )),
            None if *row == self.auto_brightness.name() => Some(self.auto_brightness.hover_card(
                config,
                clock,
                NodePlace::PanelItem,
            )),
            None => Some(
                self.gestures(
                    config,
                    PlacedReading {
                        reading: outputs,
                        place: NodePlace::PanelItem,
                    },
                )
                .hover_card(
                    self.backlight_sliders
                        .sliders
                        .values()
                        .flat_map(|backlight| backlight.sections(&self.backlights, outputs)),
                ),
            ),
        }
    }

    fn synced(&mut self, config: &Config, clock: Clock) -> NodeAction<MonitorMessage> {
        let known_backlights: Vec<Backlight> = self
            .backlights
            .get()
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        self.backlight_sliders
            .update(
                BacklightSlidersMessage::Synced(known_backlights),
                config,
                clock,
            )
            .map(MonitorMessage::BacklightSliders)
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MonitorMessage> {
        NodeAction::Batch(vec![
            self.backlight_sliders
                .update(
                    BacklightSlidersMessage::State(message.clone()),
                    config,
                    clock,
                )
                .map(MonitorMessage::BacklightSliders),
            self.auto_brightness
                .update(AutoBrightnessMessage::State(message.clone()), config, clock)
                .map(MonitorMessage::AutoBrightness),
        ])
    }
}

impl PanelNode for MonitorGroup {
    type Message = MonitorMessage;
    type Input<'input> = PlacedReading<'input, HashMap<String, OutputInfo>>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: PlacedReading<'node, HashMap<String, OutputInfo>>,
    ) -> Element<'node, MonitorMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, MonitorMessage> {
            IconGlyph::from(Phosphor::Lightbulb(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config))
                        .value(self.headline_view(config))
                        .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::Handle(_) => self.gestures(config, input).panel_item(
                row![icon_view(config), self.headline_view(config)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            ),
            NodePlace::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| match self.backlight_sliders.sliders.iter().next() {
                    Some((serial, first_backlight)) => {
                        let serial = serial.clone();
                        PanelItem::new(first_backlight.slider_view(config).map(move |message| {
                            MonitorMessage::BacklightSliders(BacklightSlidersMessage::Instance(
                                serial.clone(),
                                message,
                            ))
                        }))
                        .pressed_by(self.gestures(config, input))
                        .group_view(&self.state, config)
                    }
                    None => PanelItem::new(icon_view(config)).group_view(&self.state, config),
                })
                .into_iter()
                .chain(
                    [
                        Some(
                            self.backlight_sliders
                                .view(
                                    config,
                                    clock,
                                    self.backlight_input(input.reading, NodePlace::PanelItem),
                                )
                                .map(MonitorMessage::BacklightSliders),
                        ),
                        (self.auto_brightness.state.effective_pin() == PinState::Pinned).then(
                            || {
                                self.auto_brightness
                                    .view(config, clock, NodePlace::PanelItem)
                                    .map(MonitorMessage::AutoBrightness)
                            },
                        ),
                    ]
                    .into_iter()
                    .flatten(),
                ))
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _input: Self::Input<'node>,
    ) -> NodeGestures<'node, MonitorMessage> {
        if self.backlight_sliders.sliders.is_empty() {
            NodeGestures::default()
        } else {
            NodeGestures {
                gestures: vec![NodeGesture {
                    gesture: MouseGesture::Scroll,
                    does: Cow::Borrowed("change every backlight"),
                    response: GestureResponse::Scrolls(Rc::new(|delta| {
                        MonitorMessage::BacklightSliders(BacklightSlidersMessage::ScrollAll(delta))
                    })),
                }],
            }
        }
    }

    fn update(
        &mut self,
        message: MonitorMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MonitorMessage> {
        match message {
            MonitorMessage::Backlights(delivery) => {
                self.backlights.receive(delivery, clock);
                self.synced(config, clock)
            }
            MonitorMessage::BacklightSliders(BacklightSlidersMessage::Reread(
                reread_backlights,
            )) => {
                self.backlights.apply_command(CommandOutcome::Reread {
                    reread_fetch: Ok(reread_backlights),
                });
                self.synced(config, clock)
            }
            MonitorMessage::BacklightSliders(message) => self
                .backlight_sliders
                .update(message, config, clock)
                .map(MonitorMessage::BacklightSliders),
            MonitorMessage::AutoBrightness(message) => self
                .auto_brightness
                .update(message, config, clock)
                .map(MonitorMessage::AutoBrightness),
            MonitorMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            MonitorMessage::State(message) => {
                self.system_bus.adopt(&message);

                let opening_before = self.state.opening();
                let changed = self.state.update(message);
                if opening_before == NodeOpening::Opened
                    && self.state.opening() == NodeOpening::Closed
                {
                    self.backlight_sliders
                        .sliders
                        .values_mut()
                        .for_each(|backlight| backlight.slider.close());
                }
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<MonitorMessage> {
        Subscription::batch([
            self.system_bus
                .snapshot_subscription::<Vec<Backlight>>(|bus| bus)
                .map(MonitorMessage::Backlights),
            self.backlight_sliders
                .subscription(config)
                .map(MonitorMessage::BacklightSliders),
            self.auto_brightness
                .subscription(config)
                .map(MonitorMessage::AutoBrightness),
        ])
    }
}
