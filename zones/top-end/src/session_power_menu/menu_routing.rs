use corredo::{popovers::MenuRowLayout, theming::text_color};
use iced::{
    Alignment, Element, Task,
    widget::{Column, row},
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        BusLink, CardOffer, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
        change_groups, panel_node::PanelNode as IndexedNode,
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
        self.group_cascades(
            self.readings(idle_chain),
            config,
            clock,
            layout,
            open_submenus,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        idle_chain: ResolvedIdleChain,
    ) -> Option<HoverCard> {
        match self.group_card(key, self.readings(idle_chain), config, clock) {
            CardOffer::Card(hover_card) => Some(hover_card),
            CardOffer::NoCard => None,
        }
    }
}

impl PanelNode for SessionPowerMenu {
    type Message = SessionPowerMenuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ResolvedIdleChain;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        (): (),
        idle_chain: ResolvedIdleChain,
    ) -> Element<'node, SessionPowerMenuMessage> {
        let readings = self.readings(idle_chain);
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(self.group_views(
                    readings,
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                ))
                .into()
            }
            DrawPlacement::PanelItem => {
                row(self.group_views(readings, config, clock, DrawPlacement::PanelItem))
                    .align_y(Alignment::Center)
                    .into()
            }
            DrawPlacement::Handle(_) => IconGlyph::from(Phosphor::Power(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: SessionPowerMenuMessage,
        config: &Config,
        clock: Clock,
        idle_chain: ResolvedIdleChain,
    ) -> NodeAction<SessionPowerMenuMessage> {
        let readings = PowerMenuReadings {
            permissions: &self.permissions,
            idle_chain,
        };
        match message {
            SessionPowerMenuMessage::Family(family, _) => match self.groups.get_mut(&family) {
                Some(group) => group.update(family, message, readings, config, clock),
                None => NodeAction::None,
            },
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
                                self.groups
                                    .keys()
                                    .flat_map(|family| family.actions().iter().copied())
                                    .collect(),
                            ),
                            SessionPowerMenuMessage::PermissionsLoaded,
                        ))
                    }
                    _ => NodeAction::None,
                };
                let groups_changed = change_groups(&mut self.groups, |family, group| {
                    group.state_changed(family, shared.clone(), readings, config, clock)
                });
                NodeAction::Batch(vec![permissions_read, groups_changed])
            }
        }
    }
}
