use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Alignment, Element, Subscription, widget::row};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, Liveness,
        NodeAction, NodeGesture, NodeGestures, NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
    toggle_control::{ToggleControl, ToggleMessage, ToggleableSource},
};
use sottomano_surfaces::{
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::{Section, shown_hover_card::HoverCard},
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    screen_brightness_color::clight_auto_brightness::{
        AutoBrightnessSource, BrightnessCalibration,
    },
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
};
use sottomano_toml_config::Config;

pub struct AutoBrightnessSwitch {
    pub toggle: ToggleControl<AutoBrightnessSource>,
    pub state: IndicatorState,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum AutoBrightnessMessage {
    Toggle(ToggleMessage<AutoBrightnessSource>),
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AutoBrightnessMessage {
    fn from(message: NodeStateMessage) -> Self {
        AutoBrightnessMessage::State(message)
    }
}

impl AutoBrightnessSwitch {
    fn icon_view<'node>(&self, config: &Config) -> Element<'node, AutoBrightnessMessage> {
        let calibration = self
            .toggle
            .sample
            .get()
            .map(|brightness| brightness.calibration);
        let glyph = match calibration {
            Some(BrightnessCalibration::Fixed) => Phosphor::EyeSlash(Weight::Regular),
            Some(BrightnessCalibration::FromWebcam) | None => Phosphor::Eye(Weight::Regular),
        };
        let look = match calibration {
            Some(BrightnessCalibration::Fixed) => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
            Some(BrightnessCalibration::FromWebcam) | None => StatusLook::default(),
        };
        status_glyph(glyph.into(), look, config.theme.font.icon_size_px)
    }
}

impl PanelNode for AutoBrightnessSwitch {
    type Message = AutoBrightnessMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, AutoBrightnessMessage> {
        let gestures = self.gestures(config, ());
        let value: Element<'node, AutoBrightnessMessage> = NodeValue::from(&self.toggle.sample)
            .view(config, |_| gestures.power_glyph().view(config));
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(value)
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![self.icon_view(config), value]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value,
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, AutoBrightnessMessage> {
        let Some(brightness) = self.toggle.sample.get() else {
            return NodeGestures::default();
        };
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(AutoBrightnessSource::press_action_text(brightness)),
                response: GestureResponse::Switches {
                    position: AutoBrightnessSource::switch_position(brightness),
                    message: AutoBrightnessMessage::Pressed,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: AutoBrightnessMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<AutoBrightnessMessage> {
        match message {
            AutoBrightnessMessage::Toggle(toggle_message) => self
                .toggle
                .update_pushed(toggle_message)
                .map(AutoBrightnessMessage::Toggle)
                .into(),
            AutoBrightnessMessage::Pressed => {
                let BusLink::Connected(session_bus) = &self.session_bus else {
                    return NodeAction::None;
                };
                let BusLink::Connected(system_bus) = &self.system_bus else {
                    return NodeAction::None;
                };
                self.toggle
                    .press(&AutoBrightnessSource {
                        session_bus: session_bus.clone(),
                        system_bus: system_bus.clone(),
                    })
                    .map(AutoBrightnessMessage::Toggle)
                    .into()
            }
            AutoBrightnessMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<AutoBrightnessMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .session_bus
                .subscription(|session_bus| {
                    self.system_bus.subscription(|system_bus| {
                        pushed_subscription(AutoBrightnessSource {
                            session_bus,
                            system_bus,
                        })
                    })
                })
                .map(|delivery| AutoBrightnessMessage::Toggle(ToggleMessage::Sample(delivery))),
        }
    }
}

impl CardedNode for AutoBrightnessSwitch {
    fn name(&self) -> NodeName {
        NodeName::fixed(AutoBrightnessSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card([Section::from(&self.toggle)])
    }
}
