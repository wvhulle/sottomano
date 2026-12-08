use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Alignment, Element, Subscription, widget::row};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, Liveness,
        NodeAction, NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode, Presence,
    },
    toggle_control::{IconToggle, SwitchPresses},
    unit_switch::{ServiceReadiness, UnitSwitch, UnitSwitchFace, UnitSwitchMessage},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::systemd_units_journal::{ScopedSystemdUnit, SystemdUnitScope};
use sottomano_toml_config::Config;

pub const SUN_FOLLOW: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("Sun follow"),
    icon: Phosphor::SunHorizon(Weight::Regular),
    presses: SwitchPresses {
        turning_on: "warm the screen at sunset and cool it at sunrise again",
        turning_off: "stop shifting screen colour with the sun; keep the current temperature",
    },
};

pub fn user_service(unit_name: String) -> ScopedSystemdUnit {
    ScopedSystemdUnit {
        scope: SystemdUnitScope::UserSession,
        unit_name,
    }
}

pub struct SunFollow {
    pub switch: UnitSwitch,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum SunFollowMessage {
    Switch(UnitSwitchMessage),
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for SunFollowMessage {
    fn from(message: NodeStateMessage) -> Self {
        SunFollowMessage::State(message)
    }
}

impl SunFollow {
    pub fn presence(&self) -> Presence {
        match self.switch.activity() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, SunFollowMessage> {
        let look = match self.switch.switch_indicator(ServiceReadiness::Serving) {
            Some(indicator) => indicator.shown_status_look(),
            None => StatusLook::default(),
        };
        status_glyph(SUN_FOLLOW.icon.into(), look, config.theme.font.icon_size_px)
    }
}

impl PanelNode for SunFollow {
    type Message = SunFollowMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SunFollowMessage> {
        let gestures = self.gestures(config, ());
        let value: Element<'node, SunFollowMessage> = gestures.power_glyph().view(config);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(value)
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![self.icon_view(config), value]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value,
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, SunFollowMessage> {
        let Some(activity) = self.switch.activity() else {
            return NodeGestures::default();
        };
        let toggle = IconToggle::new(
            SUN_FOLLOW.name,
            SUN_FOLLOW.icon,
            activity,
            SUN_FOLLOW.presses,
        );
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(toggle.press_does()),
                response: GestureResponse::Switches {
                    position: toggle.switch_position,
                    message: SunFollowMessage::Pressed,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: SunFollowMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SunFollowMessage> {
        self.switch.adopt_unit(user_service(
            config.launched_programs.color_temperature_service.clone(),
        ));
        match message {
            SunFollowMessage::Switch(switch_message) => self
                .switch
                .update(switch_message, clock)
                .map(SunFollowMessage::Switch)
                .into(),
            SunFollowMessage::Pressed => self.switch.press().map(SunFollowMessage::Switch).into(),
            SunFollowMessage::State(message) => {
                self.switch.adopt_buses(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<SunFollowMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                self.switch.subscription().map(SunFollowMessage::Switch)
            }
        }
    }
}

impl CardedNode for SunFollow {
    fn name(&self) -> NodeName {
        NodeName::Named(SUN_FOLLOW.name)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = { self.switch.section(ServiceReadiness::Serving) };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
