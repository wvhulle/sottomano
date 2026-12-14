use std::{borrow::Cow, time::Duration};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{Element, Task};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    idle_chain::relative_idle_chain::ScheduledAfterIdle,
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table, shown_hover_card::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_durations::duration_text,
    shell_theme::{
        engaged_looks::glyph_looks, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::{
    ShellSource,
    login_session_presence::{
        logind_action_permissions::ActionAuthorisation, session_power_actions::SessionAction,
    },
};
use sottomano_toml_config::Config;
use tokio::time::sleep;

const PRESS_SETTLE_DELAY: Duration = Duration::from_millis(600);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionAvailability {
    pub action: SessionAction,
    pub authorisation: ActionAuthorisation,
    pub idle: ScheduledAfterIdle,
}

impl ShellSource for ActionAvailability {}

impl ActionAvailability {
    fn idle_text(self, config: &Config) -> String {
        match self.idle {
            ScheduledAfterIdle::After(after) => format!(
                "after {} idle",
                duration_text(after, config.calendar.locale)
            ),
            ScheduledAfterIdle::Disabled => "disabled in idle timeouts".to_owned(),
            ScheduledAfterIdle::Never => "not part of the idle chain".to_owned(),
        }
    }

    fn authorisation_text(self) -> &'static str {
        match self.authorisation {
            ActionAuthorisation::Unchallenged => "granted",
            ActionAuthorisation::AfterChallenge => "asks for authorisation",
        }
    }
}

#[must_use]
pub fn session_action_icon(action: SessionAction) -> Phosphor {
    let weight = Weight::Regular;
    match action {
        SessionAction::Lock => Phosphor::Lock(weight),
        SessionAction::LockAllSessions => Phosphor::LockKey(weight),
        SessionAction::ScreenOff => Phosphor::Monitor(weight),
        SessionAction::Sleep => Phosphor::Moon(weight),
        SessionAction::Suspend | SessionAction::SuspendThenHibernate => Phosphor::Bed(weight),
        SessionAction::Hibernate => Phosphor::Snowflake(weight),
        SessionAction::HybridSleep => Phosphor::CloudMoon(weight),
        SessionAction::Reboot => Phosphor::ArrowsClockwise(weight),
        SessionAction::RebootToFirmwareSetup => Phosphor::Cpu(weight),
        SessionAction::RebootToBootLoaderMenu => Phosphor::ListBullets(weight),
        SessionAction::Halt => Phosphor::Prohibit(weight),
        SessionAction::PowerOff => Phosphor::Power(weight),
        SessionAction::CancelScheduledShutdown => Phosphor::XCircle(weight),
        SessionAction::LogOut => Phosphor::SignOut(weight),
        SessionAction::TerminateSession => Phosphor::DoorOpen(weight),
        SessionAction::RestartShell => Phosphor::ArrowClockwise(weight),
    }
}

pub struct SessionActionIndicator {
    pub action: SessionAction,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum SessionActionMessage {
    Pressed,
    Settled,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for SessionActionMessage {
    fn from(message: NodeStateMessage) -> Self {
        SessionActionMessage::State(message)
    }
}

impl PanelNode for SessionActionIndicator {
    type Message = SessionActionMessage;
    type FromParent<'parent> = ActionAvailability;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SessionActionMessage> {
        let action_icon = session_action_icon(self.action);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.action.verb())
                        .icon(glyph_looks(
                            action_icon.into(),
                            StatusLook::default(),
                            config.theme.font.icon_size_px,
                        ))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                IconGlyph::from(action_icon).view(config.theme.font.icon_size_px, text_color),
            )
            .pressed_by(self.gestures(config, from_parent))
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => {
                IconGlyph::from(action_icon).view(config.theme.font.icon_size_px, text_color)
            }
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, SessionActionMessage> {
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Owned(self.action.verb().to_lowercase()),
                response: GestureResponse::Sends(SessionActionMessage::Pressed),
            }],
        }
    }

    fn update(
        &mut self,
        message: SessionActionMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SessionActionMessage> {
        match message {
            SessionActionMessage::Pressed => NodeAction::Batch(vec![
                NodeAction::Run(Task::perform(sleep(PRESS_SETTLE_DELAY), |()| {
                    SessionActionMessage::Settled
                })),
                NodeAction::Shell(ShellRequest::DismissMenu),
            ]),
            SessionActionMessage::Settled => self.action.into(),
            SessionActionMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for SessionActionIndicator {
    fn name(&self) -> NodeName {
        NodeName::fixed(self.action.verb())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card([Section::shell(
                "Action",
                &from_parent,
                config,
                clock,
                |availability, config, _clock| {
                    SectionBody::from(dictionary_table([
                        LabeledValue::new("Performs", availability.action.mechanism().to_owned()),
                        LabeledValue::new(
                            "Authorisation",
                            availability.authorisation_text().to_owned(),
                        ),
                        LabeledValue::new("Runs on idle", availability.idle_text(config)),
                    ]))
                },
            )])
    }
}
