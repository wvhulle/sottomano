use std::collections::BTreeMap;

use corredo::popovers::MenuRowLayout;
use gamepad_steer_proxy::controller_family::ControllerFamily;
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    indicator_group_key::NodeName,
    menu_handles::node_key::NodeKey,
};
use sottomano_toml_config::Config;

use super::{
    ControllerGroup, ControllerMessage, ControllerRowFromParent, GamepadMessage, ShownController,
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
        open_submenus: &[NodeKey],
    ) -> Option<CascadeGroup<'node, GamepadMessage>> {
        let custody_key = input.link.custody_key().to_owned();
        let group = self.groups.get(&custody_key)?;
        Some(
            CascadeGroup::with_rows_when_open(
                group.state.key.clone(),
                group.view(config, clock, DrawPlacement::GroupRow(layout), input, ()),
                open_submenus,
                || group.rows_view(config, clock, input, layout),
            )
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
        if group.state.key != key.group {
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
        controller: ShownController<'_>,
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
        created.map(move |message| GamepadMessage::Controller(custody_key.clone(), message))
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
