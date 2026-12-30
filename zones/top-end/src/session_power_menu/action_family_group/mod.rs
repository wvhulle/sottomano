use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
    time::Duration,
};

use corredo::theming::text_color;
use iced::{Subscription, Task};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures,
        NodeStateMessage, Presence, group_state_changed, indicator_state_changed,
        panel_node::PanelNode,
    },
    idle_chain::relative_idle_chain::{ResolvedIdleChain, ScheduledAfterIdle},
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    localized_text::localized_durations::duration_text,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::login_session_presence::{
    logind_action_permissions::Permissions,
    session_power_actions::{ActionFamily, SessionAction},
};
use sottomano_toml_config::Config;
use tokio::time::sleep;

pub use self::session_action_indicator::{
    ActionAvailability, ActionPermission, SessionActionIndicator, SessionActionMessage,
    session_action_icon,
};
use crate::session_power_menu::{SessionPowerMenu, menu_routing::SessionPowerMenuMessage};

mod session_action_indicator;

const PRESS_SETTLE_DELAY: Duration = Duration::from_millis(600);

#[derive(Clone, Copy)]
pub struct PowerMenuReadings<'parent> {
    pub permissions: &'parent Permissions,
    pub idle_chain: ResolvedIdleChain,
}

impl PowerMenuReadings<'_> {
    #[must_use]
    pub fn availability(self, action: SessionAction) -> ActionAvailability {
        ActionAvailability {
            action,
            permission: self
                .permissions
                .allowed
                .iter()
                .find(|allowed| allowed.action == action)
                .map_or(ActionPermission::Withheld, |allowed| {
                    ActionPermission::Allowed(allowed.authorisation)
                }),
            idle: self.idle_chain.scheduled(action),
        }
    }

    pub fn allowed_actions(self, family: ActionFamily) -> impl Iterator<Item = ActionAvailability> {
        family
            .actions()
            .iter()
            .map(move |action| self.availability(*action))
            .filter(|availability| availability.permission != ActionPermission::Withheld)
    }
}

struct EarliestIdleAction {
    action: SessionAction,
    idle_for: Duration,
}

fn family_icon(family: ActionFamily) -> IconGlyph {
    let weight = Weight::Regular;
    match family {
        ActionFamily::Locking => Phosphor::Lock(weight),
        ActionFamily::Sleeping => Phosphor::Moon(weight),
        ActionFamily::Shutdown => Phosphor::Power(weight),
        ActionFamily::Session => Phosphor::SignOut(weight),
    }
    .into()
}

pub struct ActionFamilyGroup {
    pub family: ActionFamily,
    pub indicators: BTreeMap<SessionAction, Box<dyn IndicatorNode<ActionFamilyGroup>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum ActionFamilyMessage {
    Indicator(KeyedChildEvent<SessionAction, SessionActionMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<SessionAction, SessionActionMessage>> for ActionFamilyMessage {
    fn from(event: KeyedChildEvent<SessionAction, SessionActionMessage>) -> Self {
        ActionFamilyMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for ActionFamilyMessage {
    fn from(message: NodeStateMessage) -> Self {
        ActionFamilyMessage::State(message)
    }
}

impl Index<SessionAction> for ActionFamilyGroup {
    type Output = dyn IndicatorNode<ActionFamilyGroup>;

    fn index(&self, key: SessionAction) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for ActionFamilyGroup {
    type ChildKey = SessionAction;
    type Child = dyn IndicatorNode<ActionFamilyGroup>;
    type ChildMessage = SessionActionMessage;
    type ChildInput<'parent> = PowerMenuReadings<'parent>;
    type Message = ActionFamilyMessage;

    fn child_keys(&self) -> impl Iterator<Item = SessionAction> {
        self.indicators.keys().copied()
    }
}

impl Display for ActionFamilyGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.family.title())
    }
}

impl From<ActionFamily> for ActionFamilyGroup {
    fn from(family: ActionFamily) -> Self {
        let state = GroupState::default();
        Self {
            family,
            indicators: family
                .actions()
                .iter()
                .map(
                    |&action| -> (SessionAction, Box<dyn IndicatorNode<ActionFamilyGroup>>) {
                        (action, Box::new(SessionActionIndicator::from(action)))
                    },
                )
                .collect(),
            state,
        }
    }
}

impl ActionFamilyGroup {
    fn headline_value<'node>(
        &self,
        config: &'node Config,
        readings: PowerMenuReadings<'_>,
    ) -> HeadlineValue<'node, ActionFamilyMessage> {
        readings
            .allowed_actions(self.family)
            .filter_map(|availability| match availability.idle {
                ScheduledAfterIdle::After(idle_for) => Some(EarliestIdleAction {
                    action: availability.action,
                    idle_for,
                }),
                ScheduledAfterIdle::Disabled | ScheduledAfterIdle::Never => None,
            })
            .min_by_key(|scheduled| scheduled.idle_for)
            .map_or(HeadlineValue::Absent, |earliest| {
                HeadlineValue::Shown(
                    panel_text(
                        &config.theme.font,
                        format!(
                            "{} after {}",
                            earliest.action,
                            duration_text(earliest.idle_for, config.calendar.locale)
                        ),
                    )
                    .into(),
                )
            })
    }
}

impl GroupNode for ActionFamilyGroup {
    type Parent = SessionPowerMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn presence(&self, input: PowerMenuReadings<'_>) -> Presence {
        match input.allowed_actions(self.family).next() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn child_input<'node>(
        &'node self,
        input: PowerMenuReadings<'node>,
    ) -> PowerMenuReadings<'node> {
        input
    }

    fn node_glyph(&self) -> IconGlyph {
        family_icon(self.family)
    }

    fn headline<'node>(
        &'node self,
        input: PowerMenuReadings<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let readings = input;
        let icon = family_icon(self.family).view(config.theme.font.icon_size_px, text_color);
        GroupHeadline {
            title: self.to_string(),
            icon,
            value: self.headline_value(config, readings),
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &ActionFamily,
        message: ActionFamilyMessage,
        _input: PowerMenuReadings<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ActionFamilyMessage> {
        match message {
            ActionFamilyMessage::Indicator(KeyedChildEvent { key: action, event }) => match event {
                ChildEvent::Node(SessionActionMessage::Pressed) => NodeAction::Batch(vec![
                    NodeAction::Run(Task::perform(sleep(PRESS_SETTLE_DELAY), move |()| {
                        ActionFamilyMessage::Indicator(KeyedChildEvent {
                            key: action,
                            event: ChildEvent::Node(SessionActionMessage::Settled),
                        })
                    })),
                    NodeAction::Shell(ShellRequest::DismissMenu),
                ]),
                ChildEvent::Node(SessionActionMessage::Settled) => action.into(),
                ChildEvent::State(message) => indicator_state_changed(
                    &mut self.indicators,
                    action,
                    message,
                    group_key,
                    &self.state,
                ),
            },
            ActionFamilyMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: PowerMenuReadings<'_>,
        _config: &Config,
    ) -> Subscription<ActionFamilyMessage> {
        Subscription::none()
    }
}

impl From<KeyedGroupMessage<ActionFamily, ActionFamilyMessage>> for SessionPowerMenuMessage {
    fn from(keyed: KeyedGroupMessage<ActionFamily, ActionFamilyMessage>) -> Self {
        SessionPowerMenuMessage::Family(keyed.key, keyed.message)
    }
}

impl TryFrom<SessionPowerMenuMessage> for ActionFamilyMessage {
    type Error = SessionPowerMenuMessage;

    fn try_from(message: SessionPowerMenuMessage) -> Result<Self, SessionPowerMenuMessage> {
        match message {
            SessionPowerMenuMessage::Family(_family, message) => Ok(message),
            other => Err(other),
        }
    }
}
