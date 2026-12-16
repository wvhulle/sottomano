use std::time::Duration;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, Space},
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode, PinState,
    },
    idle_chain::relative_idle_chain::{ResolvedIdleChain, ScheduledAfterIdle},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    localized_text::localized_durations::duration_text,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::login_session_presence::{
    logind_action_permissions::Permissions,
    session_power_actions::{ActionFamily, SessionAction},
};
use sottomano_toml_config::Config;

mod session_action_indicator;

pub use self::session_action_indicator::{
    ActionAvailability, SessionActionIndicator, SessionActionMessage, session_action_icon,
};

#[derive(Clone, Copy)]
pub struct PowerMenuReadings<'parent> {
    pub permissions: &'parent Permissions,
    pub idle_chain: ResolvedIdleChain,
}

impl PowerMenuReadings<'_> {
    pub fn family_availabilities(
        self,
        family: ActionFamily,
    ) -> impl Iterator<Item = ActionAvailability> {
        self.permissions
            .allowed
            .iter()
            .filter(move |allowed| allowed.action.family() == family)
            .map(move |allowed| ActionAvailability {
                action: allowed.action,
                authorisation: allowed.authorisation,
                idle: self.idle_chain.scheduled(allowed.action),
            })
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
    pub indicators: Vec<SessionActionIndicator>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum ActionFamilyMessage {
    Indicator(SessionAction, SessionActionMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ActionFamilyMessage {
    fn from(message: NodeStateMessage) -> Self {
        ActionFamilyMessage::State(message)
    }
}

impl From<ActionFamily> for ActionFamilyGroup {
    fn from(family: ActionFamily) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::SessionPower,
            family.title(),
        ));
        let indicators = SessionAction::ALL
            .into_iter()
            .filter(|action| action.family() == family)
            .map(|action| SessionActionIndicator {
                action,
                state: IndicatorState::from(state.row_key(&NodeName::fixed(action.verb()))),
            })
            .collect();
        Self {
            family,
            indicators,
            state,
        }
    }
}

impl ActionFamilyGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(self.family.title())
    }

    fn listed_indicators<'node>(
        &'node self,
        readings: PowerMenuReadings<'node>,
    ) -> impl Iterator<Item = ListedActionIndicator<'node>> {
        readings
            .family_availabilities(self.family)
            .filter_map(|availability| {
                self.indicators
                    .iter()
                    .find(|indicator| indicator.action == availability.action)
                    .map(|indicator| ListedActionIndicator {
                        indicator,
                        availability,
                    })
            })
    }

    fn headline_view<'node>(
        &self,
        config: &'node Config,
        readings: PowerMenuReadings<'_>,
    ) -> Element<'node, ActionFamilyMessage> {
        let earliest = readings
            .family_availabilities(self.family)
            .filter_map(|availability| match availability.idle {
                ScheduledAfterIdle::After(idle_for) => Some(EarliestIdleAction {
                    action: availability.action,
                    idle_for,
                }),
                ScheduledAfterIdle::Disabled | ScheduledAfterIdle::Never => None,
            })
            .min_by_key(|scheduled| scheduled.idle_for);
        let Some(earliest) = earliest else {
            return Space::new().into();
        };
        panel_text(
            &config.theme.font,
            format!(
                "{} after {}",
                earliest.action.verb(),
                duration_text(earliest.idle_for, config.calendar.locale)
            ),
        )
        .into()
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        readings: PowerMenuReadings<'node>,
    ) -> Vec<MenuItem<'node, ActionFamilyMessage>> {
        self.listed_indicators(readings)
            .map(|listed| {
                let action = listed.indicator.action;
                listed.indicator.state.menu_item(
                    listed
                        .indicator
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            listed.availability,
                            &self.state,
                        )
                        .map(move |message| ActionFamilyMessage::Indicator(action, message)),
                    &self.state,
                )
            })
            .collect()
    }

    fn forward_to_indicators(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ActionFamilyMessage> {
        NodeAction::Batch(
            self.indicators
                .iter_mut()
                .map(|indicator| {
                    let action = indicator.action;
                    indicator
                        .update(
                            SessionActionMessage::State(message.clone()),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(move |message| ActionFamilyMessage::Indicator(action, message))
                })
                .collect(),
        )
    }

    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        clock: Clock,
        indicator_name: &NodeName,
        readings: PowerMenuReadings<'_>,
    ) -> Option<HoverCard> {
        self.listed_indicators(readings)
            .find(|listed| listed.indicator.name() == *indicator_name)
            .map(|listed| {
                listed
                    .indicator
                    .hover_card(config, clock, listed.availability, &self.state)
            })
    }
}

impl PanelNode for ActionFamilyGroup {
    type Message = ActionFamilyMessage;
    type FromParent<'parent> = PowerMenuReadings<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        readings: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ActionFamilyMessage> {
        let icon_view =
            || family_icon(self.family).view(config.theme.font.icon_size_px, text_color);
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view())
                    .value(self.headline_view(config, readings))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_group = match self.state.pin {
                    PinState::Pinned => vec![
                        PanelItem::new(icon_view())
                            .value(self.headline_view(config, readings))
                            .group_view(&self.state, config),
                    ],
                    PinState::Unpinned => Vec::new(),
                };
                Row::with_children(
                    pinned_group.into_iter().chain(
                        self.listed_indicators(readings)
                            .filter(|listed| {
                                listed.indicator.state.effective_pin(&self.state)
                                    == PinState::Pinned
                            })
                            .map(|listed| {
                                let action = listed.indicator.action;
                                listed
                                    .indicator
                                    .view(
                                        config,
                                        clock,
                                        placement,
                                        listed.availability,
                                        &self.state,
                                    )
                                    .map(move |message| {
                                        ActionFamilyMessage::Indicator(action, message)
                                    })
                            }),
                    ),
                )
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => icon_view(),
        }
    }

    fn update(
        &mut self,
        message: ActionFamilyMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ActionFamilyMessage> {
        match message {
            ActionFamilyMessage::Indicator(action, message) => {
                let Some(indicator) = self
                    .indicators
                    .iter_mut()
                    .find(|indicator| indicator.action == action)
                else {
                    return NodeAction::None;
                };
                indicator
                    .update(message, config, clock, &self.state)
                    .map(move |message| ActionFamilyMessage::Indicator(action, message))
            }
            ActionFamilyMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_indicators(&message, config, clock),
                ])
            }
            ActionFamilyMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_indicators(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}

struct ListedActionIndicator<'node> {
    indicator: &'node SessionActionIndicator,
    availability: ActionAvailability,
}
