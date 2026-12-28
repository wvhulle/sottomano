use corredo::popovers::MenuRowLayout;
use iced::{Element, Subscription, widget::Row};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        CardOffer, CascadeGroup, ListedGroup, NodeAction, NodeTarget, Presence, ZoneMenu,
    },
    group_menus::group_menu_view::MenuHandleLook,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::latest_source_value::LatestSourceValue,
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::gamepad_steer_properties::ConnectedControllersSource;
use sottomano_toml_config::Config;

use crate::{TopStartMessage, TopStartZone};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowMenuBarHandle;

impl ZoneMenu<TopStartZone> for WindowMenuBarHandle {
    fn listed_groups(&self) -> Vec<ListedGroup> {
        Vec::new()
    }

    fn presence(&self) -> Presence {
        Presence::Unlisted
    }

    fn handle_look(
        &self,
        _controllers: &LatestSourceValue<ConnectedControllersSource>,
    ) -> MenuHandleLook {
        MenuHandleLook::default()
    }

    fn view<'node>(
        &'node self,
        _controllers: &'node LatestSourceValue<ConnectedControllersSource>,
        _config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, TopStartMessage> {
        Row::new().into()
    }

    fn cascade_groups<'node>(
        &'node self,
        _controllers: &'node LatestSourceValue<ConnectedControllersSource>,
        _config: &'node Config,
        _clock: Clock,
        _layout: MenuRowLayout,
        _open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, TopStartMessage>> {
        Vec::new()
    }

    fn card<'node>(
        &'node self,
        _card_target: &NodeTarget,
        _controllers: &'node LatestSourceValue<ConnectedControllersSource>,
        _config: &'node Config,
        _clock: Clock,
    ) -> CardOffer {
        CardOffer::NoCard
    }

    fn update(
        &mut self,
        _message: TopStartMessage,
        _controllers: &LatestSourceValue<ConnectedControllersSource>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<TopStartMessage> {
        NodeAction::None
    }

    fn subscription<'node>(
        &'node self,
        _controllers: &'node LatestSourceValue<ConnectedControllersSource>,
        _config: &'node Config,
    ) -> Subscription<TopStartMessage> {
        Subscription::none()
    }
}
