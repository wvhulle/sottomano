use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, Task, widget::Space};
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
            NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
        },
        toggle_control::SwitchPosition,
    },
    idle_chain::relative_idle_chain::StandbyArming,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::logged_failure_task,
        clock::Clock,
        sqlite_singleton_flag,
        sqlite_singleton_flag::{SingletonFlag, SingletonFlagState},
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::login_session_presence::kernel_sleep_obstacles::ExternalPower;
use sottomano_toml_config::Config;

use super::{IdlePauseMessage, IdleReadings};

pub(super) const STANDBY_ON_MAINS_NAME: &str = "Standby on mains";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalPowerStandby {
    Permitted,
    Skipped,
}

impl SingletonFlagState for ExternalPowerStandby {
    const STORED_FLAG: SingletonFlag = SingletonFlag::StandbyOnExternalPower;
    const STORED_AS_SET: Self = ExternalPowerStandby::Permitted;
    const STORED_AS_CLEARED: Self = ExternalPowerStandby::Skipped;
}

impl ExternalPowerStandby {
    const fn toggled(self) -> Self {
        match self {
            ExternalPowerStandby::Permitted => ExternalPowerStandby::Skipped,
            ExternalPowerStandby::Skipped => ExternalPowerStandby::Permitted,
        }
    }
}

impl From<ExternalPowerStandby> for SwitchPosition {
    fn from(external_power_standby: ExternalPowerStandby) -> Self {
        match external_power_standby {
            ExternalPowerStandby::Permitted => SwitchPosition::On,
            ExternalPowerStandby::Skipped => SwitchPosition::Off,
        }
    }
}

impl IdleReadings {
    pub(super) fn standby_arming(&self) -> StandbyArming {
        let Some(obstacles) = self.sleep_obstacles.get() else {
            return StandbyArming::Armed;
        };
        match (self.external_power_standby, obstacles.external_power) {
            (ExternalPowerStandby::Skipped, ExternalPower::Connected) => {
                StandbyArming::SkippedOnExternalPower
            }
            (ExternalPowerStandby::Permitted, _) | (_, ExternalPower::Disconnected) => {
                StandbyArming::Armed
            }
        }
    }

    pub(super) fn toggle_external_power_standby(&mut self) -> Task<IdlePauseMessage> {
        self.external_power_standby = self.external_power_standby.toggled();
        let persist = logged_failure_task(
            "standby on external power: save".to_owned(),
            sqlite_singleton_flag::save(self.external_power_standby),
        );
        Task::batch([persist, self.rearm()])
    }
}

pub struct StandbyRow {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum StandbyMessage {
    Toggle,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for StandbyMessage {
    fn from(message: NodeStateMessage) -> Self {
        StandbyMessage::State(message)
    }
}

impl StandbyRow {}

impl PanelNode for StandbyRow {
    type Message = StandbyMessage;
    type FromParent<'parent> = &'parent IdleReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, StandbyMessage> {
        fn icon_view<'node>(config: &Config, look: StatusLook) -> Element<'node, StandbyMessage> {
            status_glyph(
                IconGlyph::from(Phosphor::Plug(Weight::Regular)),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = StatusLook::from(SwitchPosition::from(from_parent.external_power_standby));
        let gestures = self.gestures(config, from_parent);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => {
                let power_glyph = gestures.power_glyph().view(config);
                gestures
                    .menu_row(MenuRow::new(
                        MenuRowContent::new(self.name().to_string())
                            .icon(move |engagement| icon_view(config, look.engaged_as(engagement)))
                            .value(power_glyph)
                            .toggles(self.state.toggles(config, parent_state)),
                    ))
                    .view(layout, menu_metrics(config))
            }
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, look))
                .pressed_by(gestures)
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, StandbyMessage> {
        let position = SwitchPosition::from(from_parent.external_power_standby);
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: match position {
                    SwitchPosition::On => "skip idle standby while on external power",
                    SwitchPosition::Off => "let idle standby run on external power",
                }
                .into(),
                response: GestureResponse::Switches {
                    position,
                    message: StandbyMessage::Toggle,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: StandbyMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<StandbyMessage> {
        match message {
            StandbyMessage::State(message) => self.state.update(message, parent_state),
            StandbyMessage::Toggle => NodeAction::None,
        }
    }
}

impl CardedNode for StandbyRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(STANDBY_ON_MAINS_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card(Vec::new())
    }
}
