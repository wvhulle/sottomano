use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::AlertWatch,
};
use sottomano_toml_config::Config;

use super::DynGroup;
use crate::group_menus::group_menu_state::NodeStates;

impl<'model> dyn DynGroup<'model> + 'model {
    pub(super) fn alerting_watch(
        &self,
        config: &'model Config,
        node_states: &NodeStates,
        clock: Clock,
    ) -> Vec<AlertWatch> {
        self.indicator_children(config, clock)
            .into_iter()
            .filter_map(|listed| {
                let watch = node_states.watch_of(&listed.key, listed.indicator.as_ref(), config);
                let alert = listed.indicator.alert(config, clock);
                let lines = alert.declared.alert_lines(&alert.name, listed.key, watch);
                (!lines.is_empty()).then_some(watch)
            })
            .collect()
    }
}
