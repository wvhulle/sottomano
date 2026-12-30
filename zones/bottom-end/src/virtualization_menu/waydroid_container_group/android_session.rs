use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures, Presence,
        PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::combined_section,
        value_cells::LabeledValue,
    },
    indicator_keys::waydroid_indicators::WaydroidKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_commands::waydroid_container::{
    stop_waydroid_session, waydroid_session_launch,
};
use sottomano_system_readings::{
    container_run_state::ContainerRunState,
    waydroid_container::{SessionLcdDensity, SessionUserName, WaydroidState},
};
use sottomano_toml_config::Config;

use super::{WaydroidContainerGroup, WaydroidIndicatorMessage, WaydroidReadings};
use crate::virtualization_menu::guest_power::{power_change_task, power_switched};

fn session_position(state: &WaydroidState) -> SwitchPosition {
    match state {
        WaydroidState::Session { .. } => SwitchPosition::On,
        WaydroidState::ContainerOnly | WaydroidState::Absent => SwitchPosition::Off,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AndroidSessionSection {
    Status,
}

pub struct AndroidSession {
    pub state: ChildState,
    pub sections: BTreeMap<AndroidSessionSection, SectionNode<AndroidSession>>,
    pub press_states: PressStates<AndroidSession, SwitchPosition>,
}

impl Default for AndroidSession {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                AndroidSessionSection::Status,
                SectionNode::<AndroidSession>::listed("Status", |_node, input, _config, _clock| {
                    combined_section(
                        "Status",
                        &input.listing,
                        &input.detail,
                        |_listing, detail| match &detail.state {
                            WaydroidState::Session {
                                session_state,
                                user_name,
                                lcd_density,
                            } => {
                                let user_entry = match user_name {
                                    SessionUserName::Reported(user_name) => {
                                        vec![LabeledValue::new("User", user_name.clone())]
                                    }
                                    SessionUserName::Unreported => Vec::new(),
                                };
                                let density_entry = match lcd_density {
                                    SessionLcdDensity::Reported(lcd_density) => {
                                        vec![LabeledValue::new(
                                            "Screen density",
                                            lcd_density.clone(),
                                        )]
                                    }
                                    SessionLcdDensity::Unreported => Vec::new(),
                                };
                                SectionBody::from(dictionary_table(
                                    [LabeledValue::new("Session", session_state.clone())]
                                        .into_iter()
                                        .chain(user_entry)
                                        .chain(density_entry),
                                ))
                            }
                            WaydroidState::ContainerOnly | WaydroidState::Absent => {
                                SectionBody::from(dictionary_table([LabeledValue::new(
                                    "Session", "none",
                                )]))
                            }
                        },
                    )
                }),
            )]),
            press_states: PressStates::<AndroidSession, SwitchPosition>::switched(
                |_node, input| match input.shown_state() {
                    Some(state) => PressOffer::Offered(session_position(state)),
                    None => PressOffer::Unoffered,
                },
                SwitchPressTexts {
                    turns_on: "start the Android session",
                    turns_off: "stop the Android session",
                },
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: WaydroidIndicatorMessage::SessionPressed(position),
                },
            ),
        }
    }
}

impl Display for AndroidSession {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(WaydroidKey::Session.title())
    }
}

impl Index<AndroidSessionSection> for AndroidSession {
    type Output = SectionNode<AndroidSession>;

    fn index(&self, section: AndroidSessionSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AndroidSession {
    type ChildKey = AndroidSessionSection;
    type Child = SectionNode<AndroidSession>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent WaydroidReadings;
    type Message = WaydroidIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = AndroidSessionSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WaydroidContainerGroup> for AndroidSession {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &WaydroidReadings, _clock: Clock) -> Presence {
        match input.shown_state() {
            Some(state) if state.container_run_state() == ContainerRunState::Running => {
                Presence::Listed
            }
            Some(_) | None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::DeviceMobile(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: &'node WaydroidReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, WaydroidIndicatorMessage> {
        let look = match input.shown_state() {
            Some(WaydroidState::Session { .. }) => StatusLook::default(),
            Some(WaydroidState::ContainerOnly | WaydroidState::Absent) | None => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        };
        status_glyph(self.node_glyph(), look, config.theme.font.icon_size_px)
    }

    fn value<'node>(
        &'node self,
        input: &'node WaydroidReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, WaydroidIndicatorMessage> {
        let label = match input.shown_state() {
            Some(WaydroidState::Session { session_state, .. }) => session_state.to_lowercase(),
            Some(WaydroidState::ContainerOnly | WaydroidState::Absent) | None => {
                "no session".to_owned()
            }
        };
        power_switched(
            config,
            panel_text(&config.theme.font, label).into(),
            self.press_states.offered(self, input, config).power_glyph(),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: &'node WaydroidReadings,
        config: &'node Config,
    ) -> NodeGestures<'node, WaydroidIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn update(
        &mut self,
        message: WaydroidIndicatorMessage,
        _input: &WaydroidReadings,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<WaydroidIndicatorMessage>> {
        match message {
            WaydroidIndicatorMessage::SessionPressed(SwitchPosition::On) => {
                NodeAction::Run(power_change_task(stop_waydroid_session(), |refusal| {
                    ChildEvent::Node(WaydroidIndicatorMessage::SessionRefused(refusal))
                }))
            }
            WaydroidIndicatorMessage::SessionPressed(SwitchPosition::Off) => {
                waydroid_session_launch().into()
            }
            WaydroidIndicatorMessage::SessionRefused(refusal) => {
                tracing::warn!(error = %refusal, "waydroid session change refused");
                NodeAction::None
            }
            WaydroidIndicatorMessage::ContainerPressed => NodeAction::None,
        }
    }
}
