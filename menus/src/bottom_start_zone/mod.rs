pub mod settings_menu;
use iced::{Element, Subscription};
use sottomano_surfaces::{background_runtime::clock::Clock, hover_cards::HoverCardMessage};
use sottomano_toml_config::Config;
use strum::IntoStaticStr;

use crate::{
    bottom_start_zone::settings_menu::{
        SettingsMenu, SettingsMenuInput, menu_routing::SettingsMenuMessage,
    },
    group_indicators::node_tree::{NodeAction, NodeStateMessage, PanelNode},
    group_menus::{group_menu_state::GroupMenuTopic, group_menu_view::MenuHandleBadge},
    panel_menus::{menu_update::ShellRequest, panel_zones::ZoneHandles},
};

pub struct BottomStartZone {
    pub settings: SettingsMenu,
}

#[derive(Debug, Clone, IntoStaticStr)]
pub enum BottomStartMessage {
    Settings(SettingsMenuMessage),
    Handle(HoverCardMessage),
    Shared(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct BottomStartInput<'input> {
    pub handles: ZoneHandles<'input>,
    pub settings: SettingsMenuInput<'input>,
}

impl PanelNode for BottomStartZone {
    type Message = BottomStartMessage;
    type Input<'input> = BottomStartInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: BottomStartInput<'node>,
    ) -> Element<'node, BottomStartMessage> {
        let handles = input.handles;
        handles.strip(
            config,
            [handles.menu_pill(
                config,
                GroupMenuTopic::Settings,
                MenuHandleBadge::Unbadged,
                BottomStartMessage::Handle,
                self.settings
                    .view(config, clock, input.settings)
                    .map(BottomStartMessage::Settings),
            )],
        )
    }

    fn update(
        &mut self,
        message: BottomStartMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<BottomStartMessage> {
        match message {
            BottomStartMessage::Settings(message) => self
                .settings
                .update(message, config, clock)
                .map(BottomStartMessage::Settings),
            BottomStartMessage::Handle(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            BottomStartMessage::Shared(shared) => NodeAction::Batch(vec![
                self.settings
                    .update(SettingsMenuMessage::Shared(shared.clone()), config, clock)
                    .map(BottomStartMessage::Settings),
            ]),
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<BottomStartMessage> {
        Subscription::batch([self
            .settings
            .subscription(config)
            .map(BottomStartMessage::Settings)])
    }
}
