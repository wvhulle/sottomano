use corredo::popovers::MenuRowLayout;
use sottomano_surfaces::{background_runtime::clock::Clock, menu_handles::node_key::NodeKey};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::node_tree::CascadeGroup,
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
        [
            node_states
                .appearance_group
                .cascade_group(config, clock, layout, open_submenus)
                .map(GroupMenuMessage::MenuAppearance),
            node_states
                .behaviour_group
                .cascade_group(
                    config,
                    clock,
                    layout,
                    node_states.behaviour(),
                    open_submenus,
                )
                .map(GroupMenuMessage::MenuBehaviour),
        ]
    }
}
