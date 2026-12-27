use corredo::popovers::MenuRowLayout;
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    menu_handles::node_key::NodeKey,
};
use sottomano_toml_config::Config;

use super::{HomeMenu, home_assistant_group::HomeAssistantMessage};

#[derive(Debug, Clone)]
pub enum HomeMenuMessage {
    HomeAssistant(HomeAssistantMessage),
    Shared(NodeStateMessage),
}

impl HomeMenu {
    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, HomeMenuMessage>> {
        self.home_assistant_group
            .cascade_groups(config, clock, layout, open_submenus)
            .into_iter()
            .map(|group| group.map(HomeMenuMessage::HomeAssistant))
            .collect()
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> Option<HoverCard> {
        match self.home_assistant_group.card(key, config, clock) {
            CardOffer::Card(hover_card) => Some(hover_card),
            CardOffer::NoCard => None,
        }
    }
}

impl PanelNode for HomeMenu {
    type Message = HomeMenuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, HomeMenuMessage> {
        self.home_assistant_group
            .view(config, clock, placement)
            .map(HomeMenuMessage::HomeAssistant)
    }

    fn update(
        &mut self,
        message: HomeMenuMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<HomeMenuMessage> {
        let group_message = match message {
            HomeMenuMessage::HomeAssistant(message) => message,
            HomeMenuMessage::Shared(shared) => HomeAssistantMessage::State(shared),
        };
        self.home_assistant_group
            .update(group_message, config, clock)
            .map(HomeMenuMessage::HomeAssistant)
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<HomeMenuMessage> {
        self.home_assistant_group
            .subscription(config)
            .map(HomeMenuMessage::HomeAssistant)
    }
}
