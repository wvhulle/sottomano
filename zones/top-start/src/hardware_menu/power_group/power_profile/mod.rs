use std::{borrow::Cow, iter::once, rc::Rc};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::{NodeAlert, ToastSource},
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, Liveness,
        NodeAction, NodeGesture, NodeGestures, NodeOpening, NodeStateMessage, NodeValue, PanelItem,
        PanelNode, ToastingState,
    },
    slider_control::{ControlMessage, SliderShownIndicator},
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::{
        hover_card_body::{Section, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    battery_power_profiles::{
        cpu_tuning_platform_profile::{CpuTuning, CpuTuningSource},
        power_profiles_daemon::{ConditionsSource, Profile, ProfileStatusSource},
        upower_battery_state::BatterySource,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    cpu_tuning_section::cpu_tuning_section,
    power_profile_control::{PowerProfileControl, ProfileControlMessage, commit_profile_switch},
};

mod cpu_tuning_section;
pub(super) mod power_profile_control;
mod profile_status_sections;

pub const POWER_PROFILE_NAME: &str = "Power profile";

pub struct PowerProfile {
    pub profile: PowerProfileControl,
    pub cpu_tuning: LatestSourceValue<CpuTuningSource>,
    pub state: ToastingState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum PowerProfileMessage {
    Control(ProfileControlMessage),
    Slider(ControlMessage),
    SwitchToProfile(Profile),
    CpuTuning(Result<CpuTuning, <CpuTuningSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for PowerProfileMessage {
    fn from(message: NodeStateMessage) -> Self {
        PowerProfileMessage::State(message)
    }
}

impl PowerProfile {
    pub fn status_feeds(system_bus: &BusLink<SystemBus>) -> Subscription<PowerProfileMessage> {
        Subscription::batch([
            system_bus
                .subscription(|system_bus| source_subscription(ProfileStatusSource { system_bus }))
                .map(|delivery| {
                    PowerProfileMessage::Control(ProfileControlMessage::Status(delivery))
                }),
            system_bus
                .subscription(|system_bus| source_subscription(ConditionsSource { system_bus }))
                .map(|delivery| {
                    PowerProfileMessage::Control(ProfileControlMessage::Conditions(delivery))
                }),
        ])
    }

    pub fn icon_view<'node, Message: 'node>(&self, config: &Config) -> Element<'node, Message> {
        self.profile
            .control
            .effective_icon()
            .view(config.theme.font.icon_size_px, text_color)
    }

    pub fn panel_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, PowerProfileMessage> {
        NodeValue::from(&self.profile.status).view(config, |_status| {
            self.profile
                .control
                .view(
                    config,
                    SliderShownIndicator {
                        face: self.profile.control.indicator_face(config),
                        readout: self
                            .profile
                            .control
                            .indicator_readout(config.calendar.locale),
                    },
                )
                .map(PowerProfileMessage::Slider)
        })
    }

    fn profile_alert<Message>(&self, config: &Config) -> NodeAlert<Message> {
        NodeAlert::new(
            self.profile.control.shown_status_look(config),
            ToastSource::Change(self.profile.control.change_notice(config)),
        )
        .without_recovery_highlight()
    }
}

impl PanelNode for PowerProfile {
    type Message = PowerProfileMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<BatterySource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, PowerProfileMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(
                            NodeValue::from(&self.profile.status).view(config, |_status| {
                                self.profile
                                    .control
                                    .menu_view(config)
                                    .map(PowerProfileMessage::Slider)
                            }),
                        )
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.panel_view(config)).view(
                &self.state.indicator,
                parent_state,
                config,
            ),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, PowerProfileMessage> {
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::Scroll,
                does: Cow::Borrowed("change the value"),
                response: GestureResponse::Scrolls(Rc::new(|delta| {
                    PowerProfileMessage::Slider(ControlMessage::Scroll(delta))
                })),
            }],
        }
    }

    fn update(
        &mut self,
        message: PowerProfileMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<PowerProfileMessage> {
        match message {
            PowerProfileMessage::Control(control_message) => {
                let task = self
                    .profile
                    .update(&self.system_bus, control_message, clock)
                    .map(PowerProfileMessage::Control);
                NodeAction::Batch(vec![
                    task.into(),
                    self.state.raised(
                        &self.profile_alert(config),
                        &self.name(),
                        config,
                        clock,
                        parent_state,
                    ),
                ])
            }
            PowerProfileMessage::Slider(slider_message) => self
                .profile
                .update_control(&self.system_bus, slider_message)
                .map(PowerProfileMessage::Control)
                .into(),
            PowerProfileMessage::SwitchToProfile(profile) => {
                commit_profile_switch(&self.system_bus, profile)
                    .map(PowerProfileMessage::Control)
                    .into()
            }
            PowerProfileMessage::CpuTuning(delivery) => {
                self.cpu_tuning.receive(delivery, clock);
                NodeAction::None
            }
            PowerProfileMessage::State(message @ NodeStateMessage::GroupChanged) => {
                if self.state.indicator.opening(parent_state) == NodeOpening::Closed {
                    self.profile.close();
                }
                self.state.update(message, parent_state)
            }
            PowerProfileMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<PowerProfileMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Shown => Self::status_feeds(&self.system_bus),
            Liveness::Open => Subscription::batch([
                Self::status_feeds(&self.system_bus),
                self.system_bus
                    .subscription(|system_bus| source_subscription(CpuTuningSource { system_bus }))
                    .map(PowerProfileMessage::CpuTuning),
            ]),
        }
    }
}

impl CardedNode for PowerProfile {
    fn name(&self) -> NodeName {
        NodeName::fixed(POWER_PROFILE_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections: Vec<Section> = {
            self.profile
                .sections(from_parent)
                .into_iter()
                .chain(once(self.cpu_tuning.section(cpu_tuning_section)))
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
