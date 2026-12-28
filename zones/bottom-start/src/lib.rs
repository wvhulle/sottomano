pub mod applications_menu;
pub mod settings_menu;
use iced::{Element, Subscription};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{DrawPlacement, NodeAction, NodeStateMessage, PanelNode},
    group_menus::{group_menu_state::GroupMenuTopic, group_menu_view::MenuHandleLook},
    menu_update::ShellRequest,
    panel_zones::ZoneHandles,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::HoverCardMessage,
    icon_catalog::drawable_icon_catalog::IconCatalog,
};
use sottomano_toml_config::Config;

use crate::{
    applications_menu::{
        ApplicationsFromParent, ApplicationsMenu, menu_routing::ApplicationsMenuMessage,
    },
    settings_menu::{SettingsMenu, SettingsMenuFromParent, menu_routing::SettingsMenuMessage},
};

pub struct BottomStartZone {
    pub applications: ApplicationsMenu,
    pub settings: SettingsMenu,
}

#[derive(Debug, Clone)]
pub enum BottomStartMessage {
    Applications(ApplicationsMenuMessage),
    Settings(SettingsMenuMessage),
    Handle(HoverCardMessage),
    Shared(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct BottomStartFromParent<'parent> {
    pub handles: ZoneHandles<'parent>,
    pub settings: SettingsMenuFromParent<'parent>,
}

impl BottomStartZone {
    #[must_use]
    pub fn applications_input<'zone>(
        &self,
        icon_catalog: &'zone IconCatalog,
    ) -> ApplicationsFromParent<'zone> {
        let launcher_options = self.settings.launcher_settings_group.options;
        ApplicationsFromParent {
            open_app_listing: launcher_options.open_app_listing,
            category_app_order: launcher_options.category_app_order,
            icon_catalog,
        }
    }
}

impl PanelNode for BottomStartZone {
    type Message = BottomStartMessage;
    type FromParent<'parent> = BottomStartFromParent<'parent>;
    type ParentState<'parent> = &'parent IconCatalog;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        icon_catalog: Self::ParentState<'node>,
    ) -> Element<'node, BottomStartMessage> {
        let handles = from_parent.handles;
        handles.strip(
            config,
            [
                handles.menu_pill(
                    config,
                    GroupMenuTopic::Applications,
                    MenuHandleLook::default(),
                    BottomStartMessage::Handle,
                    self.applications
                        .view(
                            config,
                            clock,
                            placement,
                            (),
                            self.applications_input(icon_catalog),
                        )
                        .map(BottomStartMessage::Applications),
                ),
                handles.menu_pill(
                    config,
                    GroupMenuTopic::Settings,
                    MenuHandleLook::default(),
                    BottomStartMessage::Handle,
                    self.settings
                        .view(config, clock, placement, from_parent.settings, ())
                        .map(BottomStartMessage::Settings),
                ),
            ],
        )
    }

    fn update(
        &mut self,
        message: BottomStartMessage,
        config: &Config,
        clock: Clock,
        icon_catalog: Self::ParentState<'_>,
    ) -> NodeAction<BottomStartMessage> {
        let applications_input = self.applications_input(icon_catalog);
        match message {
            BottomStartMessage::Applications(message) => self
                .applications
                .update(message, config, clock, applications_input)
                .map(BottomStartMessage::Applications),
            BottomStartMessage::Settings(message) => self
                .settings
                .update(message, config, clock, ())
                .map(BottomStartMessage::Settings),
            BottomStartMessage::Handle(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            BottomStartMessage::Shared(shared) => NodeAction::Batch(vec![
                self.applications
                    .update(
                        ApplicationsMenuMessage::Shared(shared.clone()),
                        config,
                        clock,
                        applications_input,
                    )
                    .map(BottomStartMessage::Applications),
                self.settings
                    .update(
                        SettingsMenuMessage::Shared(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(BottomStartMessage::Settings),
            ]),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<BottomStartMessage> {
        Subscription::batch([self
            .settings
            .subscription(config, ())
            .map(BottomStartMessage::Settings)])
    }
}
