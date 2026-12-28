use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, DrawPlacement, Liveness, NodeAction, NodeStateMessage, PanelNode,
    change_groups, panel_node::PanelNode as IndexedNode, renew_groups,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    menu_handles::{menu_group_keys::HomeGroupKey, node_key::NodeKey},
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_system_readings::{
    Source,
    home_assistant_entities::{AreaPlacement, LabelledHome, LabelledHomeSource},
};
use sottomano_toml_config::Config;

use super::{
    HomeMenu,
    home_assistant_group::{AreaMessage, HomeServerMessage, server_glyph, server_status_look},
};

#[derive(Debug, Clone)]
pub enum HomeMenuMessage {
    Home(Result<LabelledHome, <LabelledHomeSource as Source>::SourceError>),
    Server(HomeServerMessage),
    Area(AreaPlacement, AreaMessage),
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
        self.group_cascades(self.input(), config, clock, layout, open_submenus)
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> Option<HoverCard> {
        match self.group_card(key, self.input(), config, clock) {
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
        (): (),
        (): (),
    ) -> Element<'node, HomeMenuMessage> {
        match placement {
            DrawPlacement::GroupRow(layout) | DrawPlacement::IndicatorRow(layout) => {
                Column::with_children(self.group_views(
                    self.input(),
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                ))
                .into()
            }
            DrawPlacement::PanelItem => Row::with_children(self.group_views(
                self.input(),
                config,
                clock,
                DrawPlacement::PanelItem,
            ))
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => status_glyph(
                server_glyph(),
                server_status_look(&self.home),
                config.theme.font.icon_size_px,
            ),
        }
    }

    fn update(
        &mut self,
        message: HomeMenuMessage,
        config: &Config,
        clock: Clock,
        (): (),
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
                return change_groups(&mut self.groups, |key, group| {
                    group.state_changed(key, shared.clone(), input, config, clock)
                });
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

    fn subscription(&self, config: &Config, (): ()) -> Subscription<HomeMenuMessage> {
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
