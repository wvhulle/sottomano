use std::rc::Rc;

use sottomano_surfaces::{
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
};

use self::auto_brightness::AutoBrightnessSwitch;
use crate::group_indicators::{
    glyph_headline::GlyphHeadline,
    indicator_drawing::NodeIcon,
    panel_node::{
        DynIndicator, ErasedIndicator, ErasedNode, GroupScroll, IndicatorGroup, PanelNode,
    },
    slider_control::slider_control_indicator::{SliderIndicator, SliderReadout},
};

mod auto_brightness;
mod backlight;

mod output_details;

use std::{
    collections::{BTreeMap, HashMap},
    ops::RangeInclusive,
};

use iced::{Subscription, Task, mouse::ScrollDelta};
use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_commands::screen_brightness_color::clightd_backlight_writes;
use sottomano_system_readings::{
    SnapshotDelivery,
    screen_brightness_color::{
        clight_auto_brightness::AutoBrightness, clightd_backlight, clightd_backlight::Backlight,
    },
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::Config;

use crate::group_indicators::{
    slider_control::{Action, ControlMessage, SliderControl, as_percent, percent_f},
    subscribed_snapshot::{CommandOutcome, SubscribedSnapshot},
    toggle_control::{ToggleControl, ToggleMessage},
};

const PERCENT: RangeInclusive<f32> = 0.0..=100.0;
const STEP: f32 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorSource {
    Backlights,
    AutoBrightness,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorBusRequest {
    Refresh(MonitorSource),
}

#[derive(Default)]
pub struct MonitorGroup {
    backlights: SubscribedSnapshot<Vec<Backlight>>,
    sliders: BTreeMap<String, SliderControl>,
    clight: ToggleControl<AutoBrightness>,
}

#[derive(Debug)]
pub enum MonitorMessage {
    Backlights(SnapshotDelivery<Vec<Backlight>>),
    BacklightsReread(Vec<Backlight>),
    AutoBrightness(ToggleMessage<AutoBrightness>),
    BacklightCommitted(String, ControlMessage),
}

#[derive(Debug, Clone)]
pub enum MonitorInteraction {
    ScrollAllBacklights(ScrollDelta),
    Backlight(String, ControlMessage),
    AutoBrightnessPressed,
    OnBuses(MonitorBusRequest),
}

impl MonitorGroup {
    pub fn subscription(buses: &DesktopBuses) -> Subscription<MonitorMessage> {
        Subscription::batch([
            snapshot_subscription::<Vec<Backlight>>(buses.clone()).map(MonitorMessage::Backlights),
            ToggleControl::<AutoBrightness>::subscription(buses.clone())
                .map(MonitorMessage::AutoBrightness),
        ])
    }

    pub fn on_buses(request: MonitorBusRequest, buses: &DesktopBuses) -> Task<MonitorMessage> {
        let MonitorBusRequest::Refresh(source) = request;
        match source {
            MonitorSource::Backlights => {
                first_delivery::<Vec<Backlight>>(buses.clone()).map(MonitorMessage::Backlights)
            }
            MonitorSource::AutoBrightness => {
                ToggleControl::<AutoBrightness>::refresh(buses.clone())
                    .map(MonitorMessage::AutoBrightness)
            }
        }
    }

    fn close_controls(&mut self) {
        self.close_backlight_sliders(None);
    }

    pub fn group_collapsed(&mut self) {
        self.close_controls();
    }

    pub fn update(&mut self, msg: MonitorMessage, clock: Clock) -> Task<MonitorMessage> {
        match msg {
            MonitorMessage::Backlights(delivery) => {
                self.backlights.receive(delivery, clock);
                self.sync_backlight_sliders();
                Task::none()
            }
            MonitorMessage::BacklightsReread(reread_backlights) => {
                self.backlights.apply_command(CommandOutcome::Reread {
                    reread_fetch: Ok(reread_backlights),
                });
                self.sync_backlight_sliders();
                Task::none()
            }
            MonitorMessage::AutoBrightness(m) => self
                .clight
                .update(m, clock)
                .map(MonitorMessage::AutoBrightness),
            MonitorMessage::BacklightCommitted(serial, control_message) => {
                self.update_backlight(serial, control_message)
            }
        }
    }

    pub fn interact(&mut self, interaction: MonitorInteraction) -> Task<MonitorMessage> {
        match interaction {
            MonitorInteraction::ScrollAllBacklights(delta) => self.scroll_all_backlights(delta),
            MonitorInteraction::Backlight(serial, control_message) => {
                self.update_backlight(serial, control_message)
            }
            MonitorInteraction::AutoBrightnessPressed => {
                self.clight.press().map(MonitorMessage::AutoBrightness)
            }
            MonitorInteraction::OnBuses(_) => Task::none(),
        }
    }

    fn scroll_all_backlights(&mut self, delta: ScrollDelta) -> Task<MonitorMessage> {
        let serials: Vec<String> = self.sliders.keys().cloned().collect();
        Task::batch(
            serials
                .into_iter()
                .map(|serial| self.update_backlight(serial, ControlMessage::Scroll(delta))),
        )
    }

    fn sync_backlight_sliders(&mut self) {
        let list = self.backlights.get().into_iter().flatten();
        self.sliders
            .retain(|serial, _| list.clone().any(|backlight| &backlight.serial == serial));
        for backlight in list {
            self.sliders
                .entry(backlight.serial.clone())
                .or_insert_with(|| {
                    SliderControl::new(
                        format!("Backlight {}", backlight.serial),
                        PERCENT,
                        backlight::face(backlight),
                    )
                    .scroll_step(STEP)
                    .readout(|value, _| format!("{}%", as_percent(value)))
                    .announces_level("Brightness")
                })
                .update(ControlMessage::Sample(percent_f(backlight.percent)));
        }
    }

    fn update_backlight(
        &mut self,
        serial: String,
        control_message: ControlMessage,
    ) -> Task<MonitorMessage> {
        let write_settled = matches!(
            control_message,
            ControlMessage::DeviceAccepted {
                write_outcome: Ok(()),
                ..
            }
        );
        let action = match self.sliders.get_mut(&serial) {
            Some(control) => control.update(control_message),
            None => return Task::none(),
        };
        match action {
            Action::Opened => {
                self.close_backlight_sliders(Some(&serial));
                Task::none()
            }
            Action::Commit(value) => {
                let set_serial = serial.clone();
                ControlMessage::commit(
                    "backlight set",
                    value,
                    clightd_backlight_writes::set(set_serial, as_percent(value)),
                )
                .map(move |control_message| {
                    MonitorMessage::BacklightCommitted(serial.clone(), control_message)
                })
            }
            Action::None | Action::Right | Action::Adjust(_) if write_settled => Task::perform(
                clightd_backlight::poll_all(),
                MonitorMessage::BacklightsReread,
            ),
            Action::None | Action::Right | Action::Adjust(_) => Task::none(),
        }
    }

    fn close_backlight_sliders(&mut self, keep: Option<&str>) {
        for (serial, control) in &mut self.sliders {
            if Some(serial.as_str()) != keep {
                control.close();
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct MonitorPanel<'model> {
    pub monitor: &'model MonitorGroup,
    pub outputs: &'model HashMap<String, OutputInfo>,
}

impl<'model> PanelNode<'model> for MonitorPanel<'model> {
    type Message = MonitorMessage;
    type Interaction = MonitorInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Monitor.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Lightbulb(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let monitor = self.monitor;
        let outputs = self.outputs;
        monitor
            .sliders
            .iter()
            .map(|(backlight_serial, slider)| {
                ErasedIndicator(SliderIndicator {
                    slider,
                    on_control: move |control_message| {
                        MonitorInteraction::Backlight(backlight_serial.clone(), control_message)
                    },
                    describe: move |brightness_slider| {
                        monitor.backlight_hover_card(backlight_serial, brightness_slider, outputs)
                    },
                })
                .into()
            })
            .chain([ErasedIndicator(AutoBrightnessSwitch { monitor }).into()])
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for MonitorPanel<'model> {
    type Headline = Box<dyn DynIndicator<'model> + 'model>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Monitor)
    }

    fn headline(&self) -> Box<dyn DynIndicator<'model> + 'model> {
        match self.monitor.sliders.values().next() {
            Some(first_backlight) => ErasedIndicator(SliderReadout {
                slider: first_backlight,
            })
            .into(),
            None => ErasedIndicator(GlyphHeadline {
                name: NodeName::fixed(IndicatorGroupFamily::Monitor.title()),
                status: StatusLook::default(),
            })
            .into(),
        }
    }

    fn scroll(&self) -> GroupScroll<'model, MonitorInteraction> {
        if self.monitor.sliders.is_empty() {
            return GroupScroll::NotForwarded;
        }
        GroupScroll::Forwarded {
            does: "change every backlight",
            on_scroll: Rc::new(MonitorInteraction::ScrollAllBacklights),
        }
    }
}
