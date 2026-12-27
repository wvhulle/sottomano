use std::borrow::Cow;

use corredo::{
    popovers::{ControlledValue, MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, NodeValue, PanelItem, PanelNode,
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
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::combined_section,
        value_cells::LabeledValue,
    },
    indicator_group_key::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_commands::{
    sink_write_errors::GuestPowerError,
    waydroid_container::{stop_waydroid_session, waydroid_session_launch},
};
use sottomano_system_readings::waydroid_container::{
    SessionLcdDensity, SessionUserName, WaydroidState,
};
use sottomano_toml_config::Config;

use super::{WaydroidRowFromParent, waydroid_rows::SESSION_ROW_NAME};
use crate::virtualization_menu::row_power::{power_change_task, power_switched};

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
    fn look(state: &WaydroidState) -> StatusLook {
        match state {
            WaydroidState::Session { .. } => StatusLook::default(),
            WaydroidState::ContainerOnly | WaydroidState::Absent => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    pub fn value_view<'node>(
        &'node self,
        config: &'node Config,
        input: WaydroidRowFromParent<'node>,
        state: &WaydroidState,
    ) -> ControlledValue<'node, WaydroidSessionMessage> {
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
    type FromParent<'parent> = WaydroidRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, WaydroidSessionMessage> {
        fn icon_view<'node>(
            config: &Config,
            state: &WaydroidState,
        ) -> Element<'node, WaydroidSessionMessage> {
            status_glyph(
                session_glyph(),
                WaydroidSessionRow::look(state),
                config.theme.font.icon_size_px,
            )
        }

        let Some(state) = from_parent.shown_state() else {
            return NodeValue::from(from_parent.listing)
                .view(config, |_listing| Space::new().into());
        };
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            session_glyph(),
                            Self::look(state),
                            config.theme.font.icon_size_px,
                        ))
                        .controlled_value(self.value_view(config, from_parent, state))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, state))
                .value(
                    self.value_view(config, from_parent, state)
                        .joined(config.theme.spacing.item_gap),
                )
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self
                .value_view(config, from_parent, state)
                .joined(config.theme.spacing.item_gap),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, WaydroidSessionMessage> {
        let Some(state) = from_parent.shown_state() else {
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
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<WaydroidSessionMessage> {
        match message {
            WaydroidSessionMessage::Pressed(position) => match position {
                SwitchPosition::On => NodeAction::Run(power_change_task(
                    stop_waydroid_session(),
                    WaydroidSessionMessage::SessionRefused,
                )),
                SwitchPosition::Off => waydroid_session_launch().into(),
            },
            WaydroidSessionMessage::SessionRefused(refusal) => {
                tracing::warn!(error = %refusal, "waydroid session change refused");
                NodeAction::None
            }
            WaydroidSessionMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for WaydroidSessionRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(SESSION_ROW_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let row_input = from_parent;
        let sections = 'sections: {
            let Some(WaydroidState::Session {
                session_state,
                user_name,
                lcd_density,
            }) = row_input.shown_state()
            else {
                break 'sections vec![combined_section(
                    "Status",
                    row_input.listing,
                    row_input.detail,
                    |_listing, _detail| {
                        SectionBody::from(dictionary_table([LabeledValue::new("Session", "none")]))
                    },
                )];
            };
            let mut detail_entries = vec![LabeledValue::new("Session", session_state.clone())];
            if let SessionUserName::Reported(user_name) = user_name {
                detail_entries.push(LabeledValue::new("User", user_name.clone()));
            }
            if let SessionLcdDensity::Reported(lcd_density) = lcd_density {
                detail_entries.push(LabeledValue::new("Screen density", lcd_density.clone()));
            }
            vec![combined_section(
                "Status",
                row_input.listing,
                row_input.detail,
                |_listing, _detail| SectionBody::from(dictionary_table(detail_entries)),
            )]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
