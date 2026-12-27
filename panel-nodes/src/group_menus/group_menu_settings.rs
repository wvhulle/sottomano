use corredo::popovers::MenuRowLayout;
use sottomano_surfaces::{background_runtime::clock::Clock, menu_handles::node_key::NodeKey};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::node_tree::{CascadeGroup, DrawPlacement},
    group_menus::group_menu_state::{GroupMenuMessage, NodeStates},
};

pub struct GroupMenuSettingsPanel<'model> {
    pub node_states: &'model NodeStates,
}

impl<'model> GroupMenuSettingsPanel<'model> {
    #[must_use]
    pub fn cascade_groups(
        &self,
        config: &'model Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> [CascadeGroup<'model, GroupMenuMessage>; 2] {
        let node_states = self.node_states;
        let placement = DrawPlacement::GroupRow(layout);
        let appearance_group = &node_states.appearance_group;
        let behaviour_group = &node_states.behaviour_group;
        let behaviour = node_states.behaviour();
        [
            CascadeGroup::with_rows_when_open(
                appearance_group.state.key.clone(),
                appearance_group.view(config, clock, placement),
                open_submenus,
                || appearance_group.rows_view(config, clock, layout),
            )
            .map(GroupMenuMessage::MenuAppearance),
            CascadeGroup::with_rows_when_open(
                behaviour_group.state.key.clone(),
                behaviour_group.view(config, clock, placement, behaviour),
                open_submenus,
                || behaviour_group.rows_view(config, clock, layout, behaviour),
            )
            .map(GroupMenuMessage::MenuBehaviour),
        ]
    }
}
