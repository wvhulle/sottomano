use std::{collections::BTreeMap, ops::RangeInclusive};

use iced::Task;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{BusLink, NodeAction},
    slider_control::{ControlMessage, SliderAction, SliderControl, as_percent, percent_f},
};
use sottomano_surfaces::hover_cards::latest_source_value::LatestSourceValue;
use sottomano_system_commands::screen_brightness_color::clightd_backlight_writes;
use sottomano_system_readings::{
    screen_brightness_color::clightd_backlight::{self, Backlight, BacklightsSource},
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
};
use sottomano_toml_config::percentage::Percentage;

use super::{MonitorMessage, backlight};

const PERCENT: RangeInclusive<f32> = 0.0..=100.0;

#[derive(Default)]
pub struct MonitorReadings {
    pub backlights: LatestSourceValue<BacklightsSource>,
    pub sliders: BTreeMap<String, SliderControl>,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

impl MonitorReadings {
    pub(super) fn sync_sliders(&mut self) {
        let known_backlights: Vec<&Backlight> =
            self.backlights.get().into_iter().flatten().collect();
        self.sliders.retain(|serial, _slider| {
            known_backlights
                .iter()
                .any(|backlight| backlight.serial == *serial)
        });
        known_backlights.into_iter().for_each(|backlight| {
            self.sliders
                .entry(backlight.serial.clone())
                .or_insert_with(|| {
                    SliderControl::new(
                        format!("Backlight {}", backlight.serial),
                        PERCENT,
                        backlight::face(backlight),
                    )
                    .readout(|value, _| format!("{}%", as_percent(value)))
                    .announces_level("Brightness")
                })
                .update(ControlMessage::SourceReported(percent_f(backlight.percent)));
        });
    }

    pub(super) fn close_sliders(&mut self) {
        self.sliders.values_mut().for_each(SliderControl::close);
    }

    pub(super) fn controlled(
        &mut self,
        serial: String,
        control_message: ControlMessage,
        scroll_step: Percentage,
    ) -> NodeAction<MonitorMessage> {
        let write_settled = matches!(
            control_message,
            ControlMessage::LevelWriteFinished {
                write_outcome: Ok(()),
                ..
            }
        );
        let Some(slider) = self.sliders.get_mut(&serial) else {
            return NodeAction::None;
        };
        slider.scroll_by(scroll_step);
        match slider.update(control_message) {
            SliderAction::Opened => {
                self.sliders
                    .iter_mut()
                    .filter(|(other_serial, _other)| **other_serial != serial)
                    .for_each(|(_other_serial, other)| other.close());
                NodeAction::None
            }
            SliderAction::WriteLevel(value) => {
                let BusLink::Connected(session_bus) = &self.session_bus else {
                    return NodeAction::None;
                };
                let BusLink::Connected(system_bus) = &self.system_bus else {
                    return NodeAction::None;
                };
                ControlMessage::write_level(
                    "backlight set",
                    value,
                    clightd_backlight_writes::set(
                        session_bus.clone(),
                        system_bus.clone(),
                        serial.clone(),
                        as_percent(value),
                    ),
                )
                .map(move |control| MonitorMessage::BacklightControlled {
                    serial: serial.clone(),
                    control,
                })
                .into()
            }
            SliderAction::None | SliderAction::SecondaryPressed if write_settled => {
                match &self.system_bus {
                    BusLink::Connected(system_bus) => Task::perform(
                        clightd_backlight::poll_all(system_bus.clone()),
                        MonitorMessage::BacklightsReread,
                    )
                    .into(),
                    BusLink::Connecting | BusLink::ConnectionLost(_) => NodeAction::None,
                }
            }
            SliderAction::None | SliderAction::SecondaryPressed => NodeAction::None,
        }
    }
}
