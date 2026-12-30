use std::collections::BTreeMap;

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, ListedGroup, Liveness, MenuNode, NodeAction, NodeStateMessage,
    panel_node::PanelNode, renew_groups, share_state_change,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_group_keys::HomeGroupKey,
};
use sottomano_system_readings::{
    Source,
    home_assistant_entities::{AreaPlacement, LabelledHome, LabelledHomeSource},
};
use sottomano_toml_config::Config;

use super::{
    HomeMenu,
    home_assistant_group::{AreaMessage, HomeServerMessage},
};
use crate::{
    TopEndParentState, TopEndZone, home_menu::home_assistant_group::area_group::AreaGroup,
};

#[derive(Debug, Clone)]
pub enum HomeMenuMessage {
    Home(Result<LabelledHome, <LabelledHomeSource as Source>::SourceError>),
    Server(HomeServerMessage),
    Area(AreaPlacement, AreaMessage),
    Shared(NodeStateMessage),
}

impl MenuNode for HomeMenu {
    type Zone = TopEndZone;

    fn discovered_groups() -> Vec<ListedGroup> {
        vec![
            ListedGroup::discovered::<AreaGroup>(
                IndicatorGroupFamily::HomeArea,
                AreaGroup::discovered_glyph(),
                &BTreeMap::new(),
            )
            .with_discovered(AreaGroup::discovered_indicators()),
        ]
    }

    fn child_input<'node>(
        &'node self,
        _parent_state: TopEndParentState<'node>,
        _config: &'node Config,
    ) -> Self::ChildInput<'node> {
        self.input()
    }

    fn update(
        &mut self,
        message: HomeMenuMessage,
        _parent_state: TopEndParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<HomeMenuMessage> {
        let group_key = match &message {
            HomeMenuMessage::Server(_) => HomeGroupKey::Server,
            HomeMenuMessage::Area(placement, _message) => HomeGroupKey::Area(placement.clone()),
            HomeMenuMessage::Home(delivery) => {
                self.home.receive(delivery.clone(), clock);
                let fresh_keys = self.reconcile_areas();
                return renew_groups(
                    &mut self.groups,
                    |_key| true,
                    &fresh_keys,
                    &self.stored,
                    super::HomeInput {
                        home: &self.home,
                        access_token: &self.access_token,
                    },
                    config,
                    clock,
                );
            }
            HomeMenuMessage::Shared(shared) => {
                self.system_bus.adopt(shared);
                self.stored.update(shared);
                let input = super::HomeInput {
                    home: &self.home,
                    access_token: &self.access_token,
                };
                return share_state_change(&mut self.groups, shared, input, config, clock);
            }
        };
        let input = super::HomeInput {
            home: &self.home,
            access_token: &self.access_token,
        };
        match self.groups.get_mut(&group_key) {
            Some(group) => group.update(group_key, message, input, config, clock),
            None => NodeAction::None,
        }
    }

    fn subscription<'node>(
        &'node self,
        _parent_state: TopEndParentState<'node>,
        config: &'node Config,
    ) -> Subscription<HomeMenuMessage> {
        let shown = self.groups.len() == 1
            || self
                .groups
                .values()
                .any(|group| group.menu_reading_liveness() != Liveness::Closed);
        let home = match self.input().login(config) {
            Ok(login) if shown => self.system_bus.subscription(|bus| {
                source_subscription(LabelledHomeSource {
                    system_bus: bus,
                    home_assistant_login: login,
                })
                .map(HomeMenuMessage::Home)
            }),
            Ok(_) | Err(_) => Subscription::none(),
        };
        Subscription::batch([home, self.group_subscriptions(self.input(), config)])
    }
}
