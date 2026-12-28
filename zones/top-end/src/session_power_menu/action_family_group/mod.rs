use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
    time::Duration,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Task};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage,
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
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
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
    pub indicators: ChildNodes<ActionFamilyGroup>,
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
        &self.indicators[key]
    }
}

impl PanelNode for ActionFamilyGroup {
    type ChildKey = SessionAction;
    type Child = dyn IndicatorNode<ActionFamilyGroup>;
    type ChildMessage = SessionActionMessage;
    type ChildInput<'parent> = PowerMenuReadings<'parent>;
    type Message = ActionFamilyMessage;

    fn child_keys(&self) -> impl Iterator<Item = SessionAction> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for ActionFamilyGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.family.title())
    }
}

impl From<ActionFamily> for ActionFamilyGroup {
    fn from(family: ActionFamily) -> Self {
        let state = GroupState::from(IndicatorGroupKey::durable(
            IndicatorGroupFamily::SessionPower,
            family.title(),
        ));
        Self {
            family,
            indicators: family.actions().iter().fold(
                ChildNodes::default(),
                |indicators, &action| {
                    indicators.quiet(&state, action, SessionActionIndicator::from(action))
                },
            ),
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

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        readings: PowerMenuReadings<'node>,
    ) -> Vec<MenuItem<'node, ActionFamilyMessage>> {
        self.indicators
            .menu_rows(readings, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        readings: PowerMenuReadings<'node>,
    ) -> Element<'node, ActionFamilyMessage> {
        let icon = family_icon(self.family).view(config.theme.font.icon_size_px, text_color);
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: self.headline_value(config, readings),
                gestures: NodeGestures::default(),
            },
            readings,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        readings: PowerMenuReadings<'_>,
    ) -> CardOffer {
        self.indicators.named_card(row, readings, config, clock)
    }

    pub fn update(&mut self, message: ActionFamilyMessage) -> NodeAction<ActionFamilyMessage> {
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
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(action, message, &self.state)
                }
            },
            ActionFamilyMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
