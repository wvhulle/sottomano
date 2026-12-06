use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};

use self::{auto_brightness_row::AutoBrightnessRow, backlight_row::BacklightRow};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};
mod auto_brightness_row;
mod backlight_row;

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
    group_indicator::GroupIndicator,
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
                        backlight_row::face(backlight),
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
pub struct MonitorGroupNode<'model> {
    pub monitor: &'model MonitorGroup,
    pub outputs: &'model HashMap<String, OutputInfo>,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> MonitorGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Monitor)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::Monitor.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        match self.monitor.sliders.values().next() {
            Some(first_backlight) => IndicatorGroupHeader::sole(
                IndicatorGroupFamily::Monitor,
                first_backlight
                    .indicator(self.config.calendar.locale)
                    .with_headline_glyph(Phosphor::Lightbulb(Weight::Regular).into()),
            )
            .forwards_scroll(
                "change every backlight",
                MonitorInteraction::ScrollAllBacklights,
            ),
            None => IndicatorGroupHeader::sole(
                IndicatorGroupFamily::Monitor,
                GroupIndicator::glyph_only(
                    IndicatorGroupFamily::Monitor.title(),
                    Phosphor::Lightbulb(Weight::Regular).into(),
                ),
            ),
        }
    }
}

impl<'model> PanelNode<'model> for MonitorGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let monitor = self.monitor;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        monitor
            .backlight_rows(group.config, group.outputs)
            .into_iter()
            .map(|indicator| Box::new(BacklightRow { group, indicator }) as BoxedNode<'model>)
            .chain(monitor.auto_brightness_rows().into_iter().map(|indicator| {
                Box::new(AutoBrightnessRow { group, indicator }) as BoxedNode<'model>
            }))
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
