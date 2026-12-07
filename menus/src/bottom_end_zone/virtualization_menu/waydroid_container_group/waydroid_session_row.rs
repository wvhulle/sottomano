use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_commands::{
    sink_write_errors::GuestPowerError,
    waydroid_container::{start_waydroid_session, stop_waydroid_session},
};
use sottomano_system_readings::waydroid_container::{
    SessionLcdDensity, SessionUserName, WaydroidState,
};
use sottomano_toml_config::Config;

use super::{WaydroidReadings, WaydroidRowInput, waydroid_rows::SESSION_ROW_NAME};
use crate::{
    bottom_end_zone::virtualization_menu::row_power::{power_change_task, power_switched},
    group_indicators::{
        node_tree::{
            GestureResponse, IndicatorState, NodeAction, NodeGesture, NodeGestures, NodePlace,
            NodeStateMessage, NodeValue, PanelItem, PanelNode,
        },
        toggle_control::SwitchPosition,
    },
};

fn session_glyph() -> IconGlyph {
    Phosphor::DeviceMobile(Weight::Regular).into()
}

pub struct WaydroidSessionRow {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum WaydroidSessionMessage {
    Pressed(SwitchPosition),
    SessionRefused(GuestPowerError),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for WaydroidSessionMessage {
    fn from(message: NodeStateMessage) -> Self {
        WaydroidSessionMessage::State(message)
    }
}

fn session_position(state: &WaydroidState) -> SwitchPosition {
    match state {
        WaydroidState::Session { .. } => SwitchPosition::On,
        WaydroidState::ContainerOnly | WaydroidState::Absent => SwitchPosition::Off,
    }
}

impl WaydroidSessionRow {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(SESSION_ROW_NAME)
    }

    pub fn sections(&self, readings: &WaydroidReadings) -> Vec<Section> {
        let Some(WaydroidState::Session {
            session_state,
            user_name,
            lcd_density,
        }) = readings.shown_state()
        else {
            return vec![Section::new(
                "Status",
                dictionary_table([LabeledValue::new("Session", "none")]),
            )];
        };
        let mut detail_entries = vec![LabeledValue::new("Session", session_state.clone())];
        if let SessionUserName::Reported(user_name) = user_name {
            detail_entries.push(LabeledValue::new("User", user_name.clone()));
        }
        if let SessionLcdDensity::Reported(lcd_density) = lcd_density {
            detail_entries.push(LabeledValue::new("Screen density", lcd_density.clone()));
        }
        vec![Section::new("Status", dictionary_table(detail_entries))]
    }

    fn look(state: &WaydroidState) -> StatusLook {
        match state {
            WaydroidState::Session { .. } => StatusLook::default(),
            WaydroidState::ContainerOnly | WaydroidState::Absent => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    pub fn icon_view<'node>(
        &self,
        config: &Config,
        state: &WaydroidState,
    ) -> Element<'node, WaydroidSessionMessage> {
        status_glyph(
            session_glyph(),
            Self::look(state),
            config.theme.font.icon_size_px,
        )
    }

    pub fn value_view<'node>(
        &'node self,
        config: &'node Config,
        input: WaydroidRowInput<'node>,
        state: &WaydroidState,
    ) -> Element<'node, WaydroidSessionMessage> {
        let label = match state {
            WaydroidState::Session { session_state, .. } => session_state.to_lowercase(),
            WaydroidState::ContainerOnly | WaydroidState::Absent => "no session".to_owned(),
        };
        power_switched(
            config,
            panel_text(&config.theme.font, label).into(),
            self.gestures(config, input).power_glyph(),
        )
    }
}

impl PanelNode for WaydroidSessionRow {
    type Message = WaydroidSessionMessage;
    type Input<'input> = WaydroidRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: WaydroidRowInput<'node>,
    ) -> Element<'node, WaydroidSessionMessage> {
        let Some(state) = input.readings.shown_state() else {
            return NodeValue::from(&input.readings.listing)
                .view(config, |_listing| Space::new().into());
        };
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            session_glyph(),
                            Self::look(state),
                            config.theme.font.icon_size_px,
                        ))
                        .value(self.value_view(config, input, state))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, state))
                .value(self.value_view(config, input, state))
                .pressed_by(self.gestures(config, input))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input, state),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: WaydroidRowInput<'node>,
    ) -> NodeGestures<'node, WaydroidSessionMessage> {
        let Some(state) = input.readings.shown_state() else {
            return NodeGestures::default();
        };
        let position = session_position(state);
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(match position {
                    SwitchPosition::On => "stop the Android session",
                    SwitchPosition::Off => "start the Android session",
                }),
                response: GestureResponse::Switches {
                    position,
                    message: WaydroidSessionMessage::Pressed(position),
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: WaydroidSessionMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<WaydroidSessionMessage> {
        match message {
            WaydroidSessionMessage::Pressed(position) => NodeAction::Run(match position {
                SwitchPosition::On => power_change_task(
                    stop_waydroid_session(),
                    WaydroidSessionMessage::SessionRefused,
                ),
                SwitchPosition::Off => power_change_task(
                    start_waydroid_session(),
                    WaydroidSessionMessage::SessionRefused,
                ),
            }),
            WaydroidSessionMessage::SessionRefused(refusal) => {
                tracing::warn!(error = %refusal, "waydroid session change refused");
                NodeAction::None
            }
            WaydroidSessionMessage::State(message) => self.state.update(message).into(),
        }
    }
}
