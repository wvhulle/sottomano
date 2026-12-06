use iced::Task;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{shell_layer_appearance::ShellLayer, status_look::StatusLook},
    workspace_switcher::{
        empty_workspace_folding::EmptyWorkspaces,
        switcher_state::{WorkspaceSwitcher, WorkspaceSwitcherMessage, WorkspacesPlacement},
    },
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_drawing::NodeIcon,
        panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
        toggle_control::{IconToggle, SwitchPosition, SwitchPresses, ToggleIndicator},
    },
    panel_menus::{
        menu_update::{MenuUpdate, ShellRequest},
        settings_menu::layer_appearance_controls::{AppearanceMessage, LayerAppearanceControls},
    },
};

impl From<WorkspacesPlacement> for SwitchPosition {
    fn from(placement: WorkspacesPlacement) -> Self {
        match placement {
            WorkspacesPlacement::Sidebar => SwitchPosition::On,
            WorkspacesPlacement::BottomPanel => SwitchPosition::Off,
        }
    }
}

fn workspaces_sidebar_toggle(placement: WorkspacesPlacement) -> IconToggle {
    IconToggle::new(
        "Workspaces sidebar",
        Phosphor::SidebarSimple(Weight::Regular),
        placement,
        SwitchPresses {
            turning_on: "move workspaces to a sidebar on the left edge",
            turning_off: "move workspaces inline into the bottom panel",
        },
    )
}

impl From<EmptyWorkspaces> for SwitchPosition {
    fn from(empty_workspaces_mode: EmptyWorkspaces) -> Self {
        match empty_workspaces_mode {
            EmptyWorkspaces::Folded => SwitchPosition::On,
            EmptyWorkspaces::Shown => SwitchPosition::Off,
        }
    }
}

fn auto_collapse_workspaces_toggle(empty_workspaces_mode: EmptyWorkspaces) -> IconToggle {
    IconToggle::new(
        "Auto-collapse unused workspaces",
        Phosphor::CaretUp(Weight::Regular),
        empty_workspaces_mode,
        SwitchPresses {
            turning_on: "fold empty workspaces away while they are unused",
            turning_off: "keep empty workspaces listed",
        },
    )
}

#[derive(Debug, Clone)]
pub enum SidebarSettingsMessage {
    ToggleWorkspacesPlacement,
    ToggleEmptyWorkspaces,
    Appearance(AppearanceMessage),
}

pub struct SidebarSettingsGroup {
    pub layer: LayerAppearanceControls,
}

impl Default for SidebarSettingsGroup {
    fn default() -> Self {
        Self {
            layer: LayerAppearanceControls::new(ShellLayer::Sidebar),
        }
    }
}

impl SidebarSettingsGroup {
    pub fn load() -> Task<SidebarSettingsMessage> {
        LayerAppearanceControls::load(ShellLayer::Sidebar).map(SidebarSettingsMessage::Appearance)
    }

    pub fn group_collapsed(&mut self) {
        self.layer.close();
    }

    pub fn update(
        &mut self,
        settings_message: SidebarSettingsMessage,
    ) -> MenuUpdate<SidebarSettingsMessage> {
        match settings_message {
            SidebarSettingsMessage::ToggleWorkspacesPlacement => {
                ShellRequest::WorkspaceSwitcher(WorkspaceSwitcherMessage::TogglePlacement).into()
            }
            SidebarSettingsMessage::ToggleEmptyWorkspaces => {
                ShellRequest::WorkspaceSwitcher(WorkspaceSwitcherMessage::ToggleEmptyWorkspaces)
                    .into()
            }
            SidebarSettingsMessage::Appearance(appearance_message) => self
                .layer
                .update(appearance_message)
                .map(SidebarSettingsMessage::Appearance)
                .into(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct SidebarSettingsPanel<'model> {
    pub sidebar_settings: &'model SidebarSettingsGroup,
    pub workspace_switcher: &'model WorkspaceSwitcher,
}

impl<'model> PanelNode<'model> for SidebarSettingsPanel<'model> {
    type Message = SidebarSettingsMessage;
    type Interaction = SidebarSettingsMessage;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::SidebarSettings.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Sidebar(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let workspace_switcher = self.workspace_switcher;
        let layer_rows = match workspace_switcher.placement {
            WorkspacesPlacement::Sidebar => self
                .sidebar_settings
                .layer
                .nodes(SidebarSettingsMessage::Appearance)
                .into_iter()
                .collect(),
            WorkspacesPlacement::BottomPanel => Vec::new(),
        };
        [ErasedIndicator(ToggleIndicator {
            toggle: workspaces_sidebar_toggle(workspace_switcher.placement),
            interaction: SidebarSettingsMessage::ToggleWorkspacesPlacement,
            card: Vec::new(),
        })
        .into()]
        .into_iter()
        .chain(layer_rows)
        .chain([ErasedIndicator(ToggleIndicator {
            toggle: auto_collapse_workspaces_toggle(
                workspace_switcher.empty_workspace_folding.mode,
            ),
            interaction: SidebarSettingsMessage::ToggleEmptyWorkspaces,
            card: Vec::new(),
        })
        .into()])
        .collect()
    }
}

impl<'model> IndicatorGroup<'model> for SidebarSettingsPanel<'model> {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::SidebarSettings)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::SidebarSettings.title()),
            status: StatusLook::default(),
        })
    }
}
