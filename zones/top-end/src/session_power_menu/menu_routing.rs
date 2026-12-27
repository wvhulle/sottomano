use corredo::{popovers::MenuRowLayout, theming::text_color};
use iced::{
    Alignment, Element, Task,
    widget::{Column, row},
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        BusLink, CardOffer, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
    },
    idle_chain::relative_idle_chain::ResolvedIdleChain,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    indicator_group_key::NodeName,
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::login_session_presence::{
    logind_action_permissions::{self, Permissions},
    session_power_actions::ActionFamily,
};
use sottomano_toml_config::Config;

use super::{
    SessionPowerMenu,
    action_family_group::{ActionFamilyMessage, PowerMenuReadings},
};

#[derive(Debug, Clone)]
pub enum SessionPowerMenuMessage {
    Family(ActionFamily, ActionFamilyMessage),
    PermissionsLoaded(Permissions),
    Shared(NodeStateMessage),
}

impl SessionPowerMenu {
    fn readings(&self, idle_chain: ResolvedIdleChain) -> PowerMenuReadings<'_> {
        PowerMenuReadings {
            permissions: &self.permissions,
            idle_chain,
        }
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        idle_chain: ResolvedIdleChain,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, SessionPowerMenuMessage>> {
        let readings = self.readings(idle_chain);
        self.family_groups
            .iter()
            .filter(|(family, _group)| readings.allowed_actions(**family).next().is_some())
            .map(|(&family, group)| {
                CascadeGroup::with_rows_when_open(
                    group.state.key.clone(),
                    group.view(config, clock, DrawPlacement::GroupRow(layout), readings),
                    open_submenus,
                    || group.rows_view(config, clock, layout, readings),
                )
                .map(move |message| SessionPowerMenuMessage::Family(family, message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        idle_chain: ResolvedIdleChain,
    ) -> Option<HoverCard> {
        let row = NodeName::Named(key.name.clone());
        let offer = self
            .family_groups
            .values()
            .find(|group| group.state.key == key.group)?
            .card(&row, config, clock, self.readings(idle_chain));
        match offer {
            CardOffer::Card(hover_card) => Some(hover_card),
            CardOffer::NoCard => None,
        }
    }

    fn forward_to_groups(
        &mut self,
        message: &NodeStateMessage,
    ) -> NodeAction<SessionPowerMenuMessage> {
        self.family_groups
            .iter_mut()
            .map(|(&family, group)| {
                group
                    .update(ActionFamilyMessage::State(message.clone()))
                    .map(move |message| SessionPowerMenuMessage::Family(family, message))
            })
            .collect()
    }
}

impl PanelNode for SessionPowerMenu {
    type Message = SessionPowerMenuMessage;
    type FromParent<'parent> = ResolvedIdleChain;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        idle_chain: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SessionPowerMenuMessage> {
        let readings = self.readings(idle_chain);
        let groups_at = |place| {
            self.family_groups.iter().map(move |(&family, group)| {
                group
                    .view(config, clock, place, readings)
                    .map(move |message| SessionPowerMenuMessage::Family(family, message))
            })
        };
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(groups_at(DrawPlacement::GroupRow(layout))).into()
            }
            DrawPlacement::PanelItem => row(groups_at(DrawPlacement::PanelItem))
                .align_y(Alignment::Center)
                .into(),
            DrawPlacement::Handle(_) => IconGlyph::from(Phosphor::Power(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: SessionPowerMenuMessage,
        _config: &Config,
        _clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SessionPowerMenuMessage> {
        match message {
            SessionPowerMenuMessage::Family(family, message) => {
                match self.family_groups.get_mut(&family) {
                    Some(group) => group
                        .update(message)
                        .map(move |message| SessionPowerMenuMessage::Family(family, message)),
                    None => NodeAction::None,
                }
            }
            SessionPowerMenuMessage::PermissionsLoaded(permissions) => {
                self.permissions = permissions;
                NodeAction::None
            }
            SessionPowerMenuMessage::Shared(shared) => {
                self.system_bus.adopt(&shared);
                let permissions_read = match (&shared, &self.system_bus) {
                    (NodeStateMessage::BusConnectionChanged(_), BusLink::Connected(system_bus)) => {
                        NodeAction::Run(Task::perform(
                            logind_action_permissions::read(
                                system_bus.clone(),
                                self.family_groups
                                    .keys()
                                    .flat_map(|family| family.actions().iter().copied())
                                    .collect(),
                            ),
                            SessionPowerMenuMessage::PermissionsLoaded,
                        ))
                    }
                    _ => NodeAction::None,
                };
                NodeAction::Batch(vec![permissions_read, self.forward_to_groups(&shared)])
            }
        }
    }
}
