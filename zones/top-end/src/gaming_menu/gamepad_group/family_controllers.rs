use std::collections::BTreeMap;

use corredo::popovers::MenuRowLayout;
use gamepad_steer_proxy::controller_family::ControllerFamily;
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
    RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    indicator_group_identity::NodeName,
};
use sottomano_toml_config::Config;

use super::{
    ControllerGroup, ControllerMessage, ControllerRowFromParent, GamepadMessage, RosterController,
    controller_battery::ControllerBattery,
};

pub struct FamilyControllers<Family> {
    pub family: Family,
    pub groups: BTreeMap<String, ControllerGroup<Family>>,
}

impl<Family: ControllerFamily + Copy> FamilyControllers<Family> {
    #[must_use]
    pub fn new(family: Family) -> Self {
        Self {
            family,
            groups: BTreeMap::new(),
        }
    }

    pub fn cascade_group<'node>(
        &'node self,
        input: ControllerRowFromParent<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Option<CascadeGroup<'node, GamepadMessage>> {
        let custody_key = input.link.custody_key().to_owned();
        let group = self.groups.get(&custody_key)?;
        Some(
            CascadeGroup {
                identity: group.state.identity.clone(),
                header: group.view(config, clock, DrawPlacement::MenuHeader(layout), input, ()),
                rows: group.rows_view(config, clock, input, layout),
            }
            .map(move |message| GamepadMessage::Controller(custody_key.clone(), message)),
        )
    }

    pub fn group_view<'node>(
        &'node self,
        input: ControllerRowFromParent<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Option<Element<'node, GamepadMessage>> {
        let custody_key = input.link.custody_key().to_owned();
        let group = self.groups.get(&custody_key)?;
        Some(
            group
                .view(config, clock, placement, input, ())
                .map(move |message| GamepadMessage::Controller(custody_key.clone(), message)),
        )
    }

    pub fn group_card(
        &self,
        input: ControllerRowFromParent<'_>,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
    ) -> Option<HoverCard> {
        let group = self.groups.get(input.link.custody_key())?;
        if group.state.identity != key.group {
            return None;
        }
        group.card(config, clock, input, &NodeName::Named(key.name.clone()))
    }

    pub fn retain_connected(&mut self, custody_keys: &[String]) {
        self.groups
            .retain(|custody_key, _| custody_keys.contains(custody_key));
    }

    pub fn reconciled_group(
        &mut self,
        controller: RosterController<'_>,
        name: NodeName,
        stored: &RestoredStates,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GamepadMessage> {
        let custody_key = controller.link.custody_key().to_owned();
        let created = if let Some(group) = self.groups.get_mut(&custody_key) {
            group.name = name;
            NodeAction::None
        } else {
            let mut group = ControllerGroup::new(custody_key.clone(), name, self.family);
            let restored = match stored {
                RestoredStates::Restored(stored) => group.update(
                    ControllerMessage::State(NodeStateMessage::Restore(stored.clone())),
                    config,
                    clock,
                    (),
                ),
                RestoredStates::Unrestored => NodeAction::None,
            };
            self.groups.insert(custody_key.clone(), group);
            restored
        };
        let raised = self.raised_battery_alert(controller, &custody_key, config, clock);
        NodeAction::Batch(vec![created, raised])
            .map(move |message| GamepadMessage::Controller(custody_key.clone(), message))
    }

    fn raised_battery_alert(
        &self,
        controller: RosterController<'_>,
        custody_key: &str,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ControllerMessage> {
        let Some(battery) = ControllerBattery::shown_battery(controller.gamepad, controller.link)
        else {
            return NodeAction::None;
        };
        let Some(group) = self.groups.get(custody_key) else {
            return NodeAction::None;
        };
        group
            .battery
            .state
            .raised(
                &battery.alert(),
                &group.battery.name(),
                config,
                clock,
                &group.state,
            )
            .map(ControllerMessage::Battery)
    }

    pub fn routed_update(
        &mut self,
        custody_key: String,
        message: ControllerMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GamepadMessage> {
        let Some(group) = self.groups.get_mut(&custody_key) else {
            return NodeAction::None;
        };
        group
            .update(message, config, clock, ())
            .map(move |message| GamepadMessage::Controller(custody_key.clone(), message))
    }

    pub fn shared_update(
        &mut self,
        shared: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GamepadMessage> {
        NodeAction::Batch(
            self.groups
                .iter_mut()
                .map(|(custody_key, group)| {
                    let custody_key = custody_key.clone();
                    group
                        .update(ControllerMessage::State(shared.clone()), config, clock, ())
                        .map(move |message| {
                            GamepadMessage::Controller(custody_key.clone(), message)
                        })
                })
                .collect(),
        )
    }
}
