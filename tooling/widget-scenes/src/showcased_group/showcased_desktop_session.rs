use iced::Element;
use sottomano_compositor_model::{
    compositor_ids::WindowId, compositor_styling_model::AppWindowLayout,
    compositor_window_facts::WorkspaceName, compositor_window_state::CompositorWindowState,
};
use sottomano_panel_menus::group_events::GroupEvent;
use sottomano_shell_themes::{
    layer_appearance::LayerAppearance, shell_appearance::ShellAppearance,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    desktop_panels::{
        panel_frame::inward_outlined_sides,
        panel_slot_drag::PanelSlotContext,
        pointer_drag::{DragActivity, DragView},
    },
    hover_cards::{
        HoverTarget, hover_card_body::shown_hover_card::HoverCard,
        latest_source_value::LatestSourceValue,
    },
    icon_catalog::{
        drawable_icon_catalog::IconCatalog, favicons::Favicons, window_icons::WindowAssets,
    },
    window_list::{
        OutputWindows, window_sounds::WindowSounds, workspace_window_rows::browser_page_sections,
    },
    workspace_switcher::{
        captured_window_images::CapturedWindowImages,
        empty_workspace_folding::{EmptyWorkspaceFolding, EmptyWorkspaces},
        inline_strip, sidebar_column,
        switcher_state::ConfiguredWorkspaceOrder,
        workspace_hover_card,
    },
};
use sottomano_system_readings::{
    desktop_windows_apps::{
        configured_workspace_order::ConfiguredWorkspaces, desktop_entries::DesktopEntries,
        terminal_pairing::WindowProcesses, workspace_window_snapshot::Snapshot,
    },
    media_playback_audio::pipewire_audio::AudioGraphSource,
    v4l2_camera_holders::CameraHoldersSource,
};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::{
    showcase_message::ShowcaseInteraction, showcase_program::SHOWCASE_FLOAT_OFFSET_PX,
    showcased_group::SHOWCASE_OUTPUT,
};

fn configured_in_fixture_order(snapshot: &Snapshot) -> ConfiguredWorkspaces {
    snapshot
        .workspaces_for_output(SHOWCASE_OUTPUT)
        .iter()
        .filter_map(|indicator| match &indicator.name {
            WorkspaceName::Named(name) => Some(name.clone()),
            WorkspaceName::Unnamed => None,
        })
        .collect()
}

fn undragged_slot_context(
    config: &Config,
    edge: Position,
    panel_appearance: LayerAppearance,
    clock: Clock,
) -> PanelSlotContext<'_> {
    PanelSlotContext {
        config,
        edge,
        drag: DragView {
            drag: DragActivity::Idle,
            ghost_frame: panel_appearance.frame,
        },
        clock,
        panel_corner_radius_px: panel_appearance.frame.corner_radius_px,
        panel_float_offset_px: 0.0,
        compositor_window_gaps_px: 0.0,
        panel_frame_style: panel_appearance.frame,
    }
}

pub struct ShowcasedDesktopSession {
    pub output_windows: OutputWindows,
    pub compositor: CompositorWindowState,
    pub snapshot: Snapshot,
    pub icon_catalog: IconCatalog,
    pub desktop_entries: DesktopEntries,
    pub favicons: Favicons,
    pub audio_graph: LatestSourceValue<AudioGraphSource>,
    pub camera_holders: LatestSourceValue<CameraHoldersSource>,
}

impl ShowcasedDesktopSession {
    fn window_sounds(&self) -> WindowSounds<'_> {
        WindowSounds {
            graph: &self.audio_graph,
            camera_holders: &self.camera_holders,
        }
    }

    pub(super) fn sidebar_groups<'view>(
        &'view self,
        config: &'view Config,
        appearance: ShellAppearance,
        clock: Clock,
    ) -> Vec<Element<'view, ShowcaseInteraction>> {
        sidebar_column::vertical_view(
            &self.snapshot,
            SHOWCASE_OUTPUT,
            &ConfiguredWorkspaceOrder::Read(configured_in_fixture_order(&self.snapshot)),
            &EmptyWorkspaceFolding::new(EmptyWorkspaces::Shown),
            appearance.sidebar.frame.drawn_corners(
                inward_outlined_sides(Position::Left).all_when_floating(SHOWCASE_FLOAT_OFFSET_PX),
            ),
            undragged_slot_context(config, Position::Left, appearance.panels.look, clock),
            sidebar_column::SidebarForm::Named,
        )
        .map(|workspaces| workspaces.map(ShowcaseInteraction::from))
        .into_iter()
        .collect()
    }

    pub(super) fn workspaces_and_windows<'view>(
        &'view self,
        config: &'view Config,
        appearance: ShellAppearance,
        clock: Clock,
    ) -> Vec<Element<'view, ShowcaseInteraction>> {
        let snapshot = &self.snapshot;
        let workspaces = inline_strip::inline_view(
            snapshot,
            SHOWCASE_OUTPUT,
            &ConfiguredWorkspaceOrder::Read(configured_in_fixture_order(snapshot)),
            &EmptyWorkspaceFolding::new(EmptyWorkspaces::Shown),
            undragged_slot_context(config, Position::Bottom, appearance.panels.look, clock),
        )
        .map(|workspaces| workspaces.map(ShowcaseInteraction::from));
        let windows = self
            .output_windows
            .view::<GroupEvent>(
                snapshot,
                WindowAssets {
                    icon_catalog: &self.icon_catalog,
                    desktop_entries: &self.desktop_entries,
                    favicons: &self.favicons,
                },
                self.window_sounds(),
                SHOWCASE_OUTPUT,
                undragged_slot_context(config, Position::Bottom, appearance.panels.look, clock),
            )
            .map(|element| element.map(ShowcaseInteraction::from));
        workspaces.into_iter().chain(windows).collect()
    }

    pub(super) fn standalone_hover_card(
        &self,
        target: &HoverTarget,
        config: &Config,
        clock: Clock,
    ) -> Option<HoverCard> {
        let window_press_actions = |window: WindowId| {
            self.output_windows.window_press_actions(
                &self.snapshot,
                self.window_sounds(),
                window,
                config,
            )
        };
        match target {
            HoverTarget::Window(window) => Some(HoverCard::new(
                self.snapshot
                    .all_windows()
                    .filter(|window_entry| window_entry.id == *window)
                    .flat_map(browser_page_sections)
                    .chain(
                        self.output_windows
                            .window_list
                            .process_sections(&WindowProcesses::default()),
                    )
                    .collect::<Vec<_>>(),
                window_press_actions(*window),
                Vec::new(),
            )),
            HoverTarget::Workspace(workspace) => Some(HoverCard::new(
                workspace_hover_card::hover_card(
                    &self.snapshot,
                    &self.icon_catalog,
                    AppWindowLayout::default(),
                    *workspace,
                    &CapturedWindowImages::default(),
                    config,
                    clock,
                ),
                Vec::new(),
                Vec::new(),
            )),
            _ => None,
        }
    }
}
