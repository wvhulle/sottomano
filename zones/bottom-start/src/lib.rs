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
    settings_menu::{SettingsMenu, SettingsParentState, menu_routing::SettingsMenuMessage},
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
}

#[derive(Clone, Copy)]
pub struct BottomStartParentState<'parent> {
    pub icon_catalog: &'parent IconCatalog,
    pub settings: SettingsParentState<'parent>,
}

impl BottomStartZone {
    #[must_use]
    pub fn applications_input<'zone>(
        &self,
        icon_catalog: &'zone IconCatalog,
    ) -> ApplicationsFromParent<'zone> {
        let launcher_options = self.settings.shell_settings.launcher;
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
    type ParentState<'parent> = BottomStartParentState<'parent>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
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
                            self.applications_input(parent_state.icon_catalog),
                        )
                        .map(BottomStartMessage::Applications),
                ),
                handles.menu_pill(
                    config,
                    GroupMenuTopic::Settings,
                    MenuHandleLook::default(),
                    BottomStartMessage::Handle,
                    self.settings
                        .view(config, clock, placement, (), parent_state.settings)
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
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<BottomStartMessage> {
        let applications_input = self.applications_input(parent_state.icon_catalog);
        match message {
            BottomStartMessage::Applications(message) => self
                .applications
                .update(message, config, clock, applications_input)
                .map(BottomStartMessage::Applications),
            BottomStartMessage::Settings(message) => self
                .settings
                .update(message, config, clock, parent_state.settings)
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
                        parent_state.settings,
                    )
                    .map(BottomStartMessage::Settings),
            ]),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<BottomStartMessage> {
        self.settings
            .subscription(config, parent_state.settings)
            .map(BottomStartMessage::Settings)
    }
}
