use std::{
    collections::BTreeMap,
    fmt::{Display, Formatter, Result as FmtResult},
};

use corredo::press_actions::MouseGesture;
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        GestureResponse, IndexedIndicator, IndicatorNode, IndicatorState, Presence, PressStates,
        SectionNode,
        press_states::{PressNode, PressOffer},
    },
    idle_chain::relative_idle_chain::ScheduledAfterIdle,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_durations::duration_text,
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::{
    ShellSource,
    login_session_presence::{
        logind_action_permissions::ActionAuthorisation, session_power_actions::SessionAction,
    },
};
use sottomano_toml_config::Config;

use super::{ActionFamilyGroup, PowerMenuReadings};

const ACTION_SECTION_TITLE: &str = "Action";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionPermission {
    Allowed(ActionAuthorisation),
    Withheld,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionAvailability {
    pub action: SessionAction,
    pub permission: ActionPermission,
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
        match self.permission {
            ActionPermission::Allowed(ActionAuthorisation::Unchallenged) => "granted",
            ActionPermission::Allowed(ActionAuthorisation::AfterChallenge) => {
                "asks for authorisation"
            }
            ActionPermission::Withheld => "not permitted",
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

#[derive(Debug, Clone)]
pub enum SessionActionMessage {
    Pressed,
    Settled,
}

pub struct SessionActionIndicator {
    pub action: SessionAction,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SessionActionSection {
    Action,
}

pub fn session_action_indicator(
    action: SessionAction,
) -> IndexedIndicator<SessionActionIndicator, SessionActionSection, ()> {
    IndexedIndicator {
        node: SessionActionIndicator { action },
        sections: BTreeMap::from([(
            SessionActionSection::Action,
            SectionNode::<SessionActionIndicator>::listed(
                ACTION_SECTION_TITLE,
                |node, readings, config, clock| {
                    Section::shell(
                        ACTION_SECTION_TITLE,
                        &readings.availability(node.action),
                        config,
                        clock,
                        action_body,
                    )
                },
            ),
        )]),
        press_states: PressStates {
            current: |_node, _readings| PressOffer::Offered(()),
            presses: BTreeMap::from([(
                (),
                vec![PressNode {
                    gesture: MouseGesture::LeftClick,
                    does: "run this action",
                    respond: |_node, (), _readings, _config| {
                        GestureResponse::Sends(SessionActionMessage::Pressed)
                    },
                }],
            )]),
        },
    }
}

fn action_body(availability: &ActionAvailability, config: &Config, _clock: Clock) -> SectionBody {
    SectionBody::from(dictionary_table([
        LabeledValue::new("Performs", availability.action.mechanism().to_owned()),
        LabeledValue::new(
            "Authorisation",
            availability.authorisation_text().to_owned(),
        ),
        LabeledValue::new("Runs on idle", availability.idle_text(config)),
    ]))
}

impl Display for SessionActionIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        self.action.fmt(formatter)
    }
}

impl IndicatorNode for SessionActionIndicator {
    type Group = ActionFamilyGroup;

    fn presence(&self, readings: PowerMenuReadings<'_>) -> Presence {
        match readings.availability(self.action).permission {
            ActionPermission::Allowed(_) => Presence::Listed,
            ActionPermission::Withheld => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _readings: PowerMenuReadings<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SessionActionMessage> {
        status_glyph(
            session_action_icon(self.action).into(),
            StatusLook::default(),
            config.theme.font.icon_size_px,
        )
    }
}
