use std::ops::Index;

use sottomano_panel_nodes::group_indicators::{
    node_tree::{BusLink, NodeAction},
    slider_control::{ControlMessage, SliderAction, SliderControl, as_percent},
    unit_switch::UnitSwitch,
};
use sottomano_surfaces::hover_cards::latest_source_value::LatestSourceValue;
use sottomano_system_commands::screen_brightness_color::gammarelay_color_writes;
use sottomano_system_readings::{
    container_run_state::RunChange,
    screen_brightness_color::gammarelay_color_temperature::ColorTemperatureSource,
    system_protocol_clients::dbus_desktop_buses::SessionBus,
};
use sottomano_toml_config::percentage::Percentage;

use super::{
    ColorTemperatureMessage,
    gamma_slider::{GammaSetting, as_kelvin},
};

pub struct ColorTemperatureReadings {
    pub gamma: LatestSourceValue<ColorTemperatureSource>,
    pub warmth: SliderControl,
    pub dimming: SliderControl,
    pub sun_follow: UnitSwitch,
    pub session_bus: BusLink<SessionBus>,
}

impl Index<GammaSetting> for ColorTemperatureReadings {
    type Output = SliderControl;

    fn index(&self, setting: GammaSetting) -> &SliderControl {
        match setting {
            GammaSetting::Warmth => &self.warmth,
            GammaSetting::Dimming => &self.dimming,
        }
    }
}

impl ColorTemperatureReadings {
    pub(super) fn control_dimming(
        &mut self,
        control_message: ControlMessage,
        scroll_step: Percentage,
    ) -> NodeAction<ColorTemperatureMessage> {
        self.dimming.scroll_by(scroll_step);
        match self.dimming.update(control_message) {
            SliderAction::Opened => {
                self.warmth.close();
                NodeAction::None
            }
            SliderAction::WriteLevel(value) => {
                let BusLink::Connected(session_bus) = &self.session_bus else {
                    return NodeAction::None;
                };
                ControlMessage::write_level(
                    "gamma dim",
                    value,
                    gammarelay_color_writes::set_brightness(session_bus.clone(), as_percent(value)),
                )
                .map(|control| ColorTemperatureMessage::GammaControlled {
                    setting: GammaSetting::Dimming,
                    control,
                })
                .into()
            }
            SliderAction::None | SliderAction::SecondaryPressed => NodeAction::None,
        }
    }

    pub(super) fn control_warmth(
        &mut self,
        control_message: ControlMessage,
    ) -> NodeAction<ColorTemperatureMessage> {
        match self.warmth.update(control_message) {
            SliderAction::Opened => {
                self.dimming.close();
                NodeAction::None
            }
            SliderAction::WriteLevel(value) => {
                let BusLink::Connected(session_bus) = &self.session_bus else {
                    return NodeAction::None;
                };
                let temperature_write =
                    gammarelay_color_writes::set_temperature(session_bus.clone(), as_kelvin(value));
                self.sun_follow
                    .request(RunChange::Stop)
                    .map(ColorTemperatureMessage::SunFollow)
                    .chain(
                        ControlMessage::write_level("gamma temperature", value, temperature_write)
                            .map(|control| ColorTemperatureMessage::GammaControlled {
                                setting: GammaSetting::Warmth,
                                control,
                            }),
                    )
                    .into()
            }
            SliderAction::None | SliderAction::SecondaryPressed => NodeAction::None,
        }
    }
}
