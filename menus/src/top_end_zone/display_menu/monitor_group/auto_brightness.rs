use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Alignment, Element, Subscription, widget::row};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_commands::screen_brightness_color::clight_calibration_writes;
use sottomano_system_readings::{
    SnapshotSource,
    screen_brightness_color::clight_auto_brightness::{AutoBrightness, BrightnessCalibration},
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};
use sottomano_toml_config::Config;

use crate::group_indicators::{
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GestureResponse, IndicatorState, Liveness, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
    toggle_control::{SwitchPosition, ToggleControl, ToggleMessage, ToggleableSource},
};

impl ToggleableSource for AutoBrightness {
    fn toggled_value(&self) -> Self {
        AutoBrightness {
            calibration: self.calibration.flipped(),
        }
    }

    fn apply_toggle(&self) -> impl Future<Output = Result<(), BusReadError>> + Send + 'static {
        clight_calibration_writes::flip()
    }

    fn switch_position(&self) -> SwitchPosition {
        match self.calibration {
            BrightnessCalibration::FromWebcam => SwitchPosition::On,
            BrightnessCalibration::Fixed => SwitchPosition::Off,
        }
    }

    fn press_action_text(&self) -> &'static str {
        match self.calibration {
            BrightnessCalibration::FromWebcam => {
                "stop setting brightness from webcam light; keep the current level"
            }
            BrightnessCalibration::Fixed => "set brightness from the light the webcam sees",
        }
    }
}

pub struct AutoBrightnessSwitch {
    pub toggle: ToggleControl<AutoBrightness>,
    pub state: IndicatorState,
    pub session_bus: BusLink<SessionBus>,
}

#[derive(Debug, Clone)]
pub enum AutoBrightnessMessage {
    Toggle(ToggleMessage<AutoBrightness>),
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

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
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
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![self.icon_view(config), value]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, config),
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
                does: Cow::Borrowed(brightness.press_action_text()),
                response: GestureResponse::Switches {
                    position: brightness.switch_position(),
                    message: AutoBrightnessMessage::Pressed,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: AutoBrightnessMessage,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<AutoBrightnessMessage> {
        match message {
            AutoBrightnessMessage::Toggle(toggle_message) => self
                .toggle
                .update(toggle_message, clock)
                .map(AutoBrightnessMessage::Toggle)
                .into(),
            AutoBrightnessMessage::Pressed => self
                .toggle
                .press()
                .map(AutoBrightnessMessage::Toggle)
                .into(),
            AutoBrightnessMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.state.update(message)
            }
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<AutoBrightnessMessage> {
        match self.state.liveness() {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .session_bus
                .snapshot_subscription::<AutoBrightness>(|bus| bus)
                .map(|delivery| AutoBrightnessMessage::Toggle(ToggleMessage::Sample(delivery))),
        }
    }
}

impl CardedNode for AutoBrightnessSwitch {
    fn name(&self) -> NodeName {
        NodeName::fixed(AutoBrightness::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(self.toggle.hover_card())
    }
}
