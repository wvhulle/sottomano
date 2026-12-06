use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{MouseGesture, hover_card_body::Section},
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_commands::screen_brightness_color::clight_calibration_writes;
use sottomano_system_readings::{
    SnapshotSource,
    screen_brightness_color::clight_auto_brightness::{AutoBrightness, BrightnessCalibration},
    system_protocol_clients::dbus_desktop_buses::BusReadError,
};
use sottomano_toml_config::Config;

use super::{MonitorBusRequest, MonitorGroup, MonitorInteraction, MonitorSource};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::NodeIcon,
        panel_node::{Held, Indicator, PanelNode, Press, Refresh},
        toggle_control::{SwitchPosition, ToggleableSource},
    },
    panel_menus::display_menu::monitor_group::MonitorMessage,
};

const AUTO_BRIGHTNESS_GLYPH: Phosphor = Phosphor::Eye(Weight::Regular);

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

pub struct AutoBrightnessSwitch<'model> {
    pub monitor: &'model MonitorGroup,
}

impl<'model> PanelNode<'model> for AutoBrightnessSwitch<'model> {
    type Message = MonitorMessage;
    type Interaction = MonitorInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(AutoBrightness::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            match self
                .monitor
                .clight
                .sample
                .get()
                .map(|brightness| brightness.calibration)
            {
                Some(BrightnessCalibration::Fixed) => Phosphor::EyeSlash(Weight::Regular).into(),
                Some(BrightnessCalibration::FromWebcam) | None => AUTO_BRIGHTNESS_GLYPH.into(),
            },
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.monitor.clight.hover_card()
    }
}

impl<'model> Indicator<'model> for AutoBrightnessSwitch<'model> {
    type Reading = AutoBrightness;

    fn reading(&self) -> Held<'model, AutoBrightness> {
        Held::from(&self.monitor.clight.sample)
    }

    fn alert(
        &self,
        brightness: &'model AutoBrightness,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            AutoBrightness::NAME,
            match brightness.calibration {
                BrightnessCalibration::FromWebcam => StatusLook::default(),
                BrightnessCalibration::Fixed => StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
            },
        )
    }

    fn pressed(
        &self,
        brightness: &'model AutoBrightness,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, MonitorInteraction> {
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: brightness.switch_position(),
                does: brightness.press_action_text(),
                interaction: MonitorInteraction::AutoBrightnessPressed,
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<MonitorMessage, MonitorInteraction> {
        Refresh::Interaction(MonitorInteraction::OnBuses(MonitorBusRequest::Refresh(
            MonitorSource::AutoBrightness,
        )))
    }
}
