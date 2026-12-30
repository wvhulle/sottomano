use sottomano_compositor_model::compositor_ids::{WindowId, WorkspaceId};
use sottomano_system_readings::{
    desktop_windows_apps::{
        nix_package_facts::NixPackageFactsSource,
        process_tree_inspection::{InspectionSource, ProcessSource},
    },
    system_protocol_clients::dbus_desktop_buses::SessionBus,
};
mod slot_extras;
mod window_process_hover;
pub use window_process_hover::browser_page_sections;
mod window_slot;
mod workspace_row_view;
mod workspace_slide_tracking;

use std::collections::HashMap;

use iced::{Element, Subscription, widget::container};
use slot_extras::{Extras, process_extras, slot_press_actions};
use sottomano_app_integration::{browser::firefox::is_firefox, window_caption::WindowCaption};
use sottomano_bus_contract::browser_page_reports::{BrowserTabId, TabCommand};
use sottomano_compositor_model::compositor_window_facts::{WindowAppId, WindowPid};
use sottomano_system_readings::{
    desktop_windows_apps::{
        kde_job_view_progress::{self, JobProgress},
        nix_package_facts::{Error as NixFactsError, NixPackageFacts},
        process_tree_inspection::{Error as ProcessError, Inspection, Process},
        unity_launcher_badges::{self, LauncherEntries, LauncherProgress},
        workspace_window_snapshot,
    },
    media_playback_audio::pipewire_audio::ProcessId,
};
use sottomano_toml_config::{Config, element_visibility::ElementVisibility};
use window_process_hover::ProcessHover;
use workspace_slide_tracking::OutputWorkspaces;

use crate::{
    background_runtime::clock::Clock,
    desktop_panels::{
        panel_slot_drag::{DragMessage, PanelSlotContext, window_source_workspace},
        panel_zone_items::PanelGroupViews,
        pointer_drag::DragView,
    },
    hover_cards::{HoverCardMessage, PressAction, hover_source_value::HoverSourceValue},
    icon_catalog::window_icons::WindowAssets,
    window_list::{
        WindowDownloadLine, WindowRowLayout, WindowTitleLength, process_tree::Folding,
        window_sounds::WindowSounds,
    },
};

fn maximum_window_title_width_px(config: &Config) -> f32 {
    config
        .window_list
        .maximum_window_title_width
        .resolve(config.theme.font.text_size_px)
}

fn capped_window_title<'view, Message: 'view>(
    title: impl Into<Element<'view, Message>>,
    config: &Config,
    window_title_length: WindowTitleLength,
) -> Element<'view, Message> {
    match window_title_length {
        WindowTitleLength::Capped => container(title)
            .max_width(maximum_window_title_width_px(config))
            .clip(true)
            .into(),
        WindowTitleLength::Full => title.into(),
    }
}

#[derive(Default)]
pub struct WindowList {
    pub row_layout: WindowRowLayout,
    pub title_length: WindowTitleLength,
    pub download_line: WindowDownloadLine,
    launcher: LauncherEntries,
    jobs: JobProgress,
    folding: Folding,
    hovered_window: ProcessHover,
    process_tree: HoverSourceValue<ProcessSource>,
    inspection: HoverSourceValue<InspectionSource>,
    package_facts: HoverSourceValue<NixPackageFactsSource>,
    output_workspaces: HashMap<String, OutputWorkspaces>,
}

fn shown_workspace(
    compositor: &workspace_window_snapshot::Snapshot,
    output: &str,
    drag: &DragView,
) -> Option<WorkspaceId> {
    window_source_workspace(drag)
        .filter(|source| {
            compositor
                .workspaces_for_output(output)
                .iter()
                .any(|indicator| indicator.id == *source)
        })
        .or_else(|| compositor.active_workspace_id(output))
}

#[derive(Debug)]
pub enum WindowListMessage {
    LauncherEntriesChanged(LauncherEntries),
    JobsChanged(JobProgress),
    ProcessTreeScanned(Result<Process, ProcessError>),
    ProcessInspected(Box<Result<Inspection, ProcessError>>),
    PackageFactsRead(Box<Result<NixPackageFacts, NixFactsError>>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioToggleTarget {
    WindowProcess(ProcessId),
    BrowserTab(TabCommandTarget),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabCommandTarget {
    pub browser_pid: ProcessId,
    pub tab_id: BrowserTabId,
    pub command: TabCommand,
}

#[derive(Debug, Clone)]
pub enum WindowListInteraction {
    ToggleAudio(AudioToggleTarget),
    CommandTab(TabCommandTarget),
    HoverCard(HoverCardMessage),
    ProcessFoldToggled(ProcessId),
    Drag(DragMessage),
    WorkspaceSlideSettled(String),
}

#[derive(Debug, Clone, Copy)]
pub enum Action {
    None,
    ToggleAudio(AudioToggleTarget),
    CommandTab(TabCommandTarget),
    Drag(DragMessage),
}

impl WindowList {
    pub fn session_bus_subscription(session_bus: &SessionBus) -> Subscription<WindowListMessage> {
        Subscription::batch([
            Subscription::run_with(session_bus.clone(), kde_job_view_progress::job_progress)
                .map(WindowListMessage::JobsChanged),
            Subscription::run_with(session_bus.clone(), unity_launcher_badges::entry_updates)
                .map(WindowListMessage::LauncherEntriesChanged),
        ])
    }

    pub fn update(&mut self, msg: WindowListMessage, clock: Clock) -> Action {
        match msg {
            WindowListMessage::LauncherEntriesChanged(entries) => {
                self.launcher = entries;
                Action::None
            }
            WindowListMessage::JobsChanged(jobs) => {
                self.jobs = jobs;
                Action::None
            }
            WindowListMessage::ProcessTreeScanned(fetched) => {
                self.process_tree.receive(fetched, clock);
                Action::None
            }
            WindowListMessage::ProcessInspected(fetched) => {
                self.inspection.receive(*fetched, clock);
                Action::None
            }
            WindowListMessage::PackageFactsRead(fetched) => {
                self.package_facts.receive(*fetched, clock);
                Action::None
            }
        }
    }

    pub fn interact(&mut self, interaction: &WindowListInteraction) -> Action {
        match interaction {
            WindowListInteraction::ToggleAudio(target) => Action::ToggleAudio(*target),
            WindowListInteraction::CommandTab(target) => Action::CommandTab(*target),
            WindowListInteraction::HoverCard(_) => Action::None,
            WindowListInteraction::ProcessFoldToggled(pid) => {
                self.folding.toggle(*pid);
                Action::None
            }
            WindowListInteraction::Drag(drag) => Action::Drag(*drag),
            WindowListInteraction::WorkspaceSlideSettled(output) => {
                self.settle_workspace_slide(output);
                Action::None
            }
        }
    }

    #[must_use]
    pub fn pill_views<'view>(
        &'view self,
        compositor: &workspace_window_snapshot::Snapshot,
        icons: WindowAssets<'view>,
        sounds: WindowSounds<'_>,
        output: &str,
        slot_context: PanelSlotContext<'_>,
    ) -> PanelGroupViews<'view, WindowListInteraction> {
        let Some(workspace) = shown_workspace(compositor, output, &slot_context.drag) else {
            return Vec::new().into();
        };
        self.workspace_pills(compositor, icons, sounds, workspace, slot_context)
    }

    #[must_use]
    pub fn window_press_actions(
        &self,
        compositor: &workspace_window_snapshot::Snapshot,
        sounds: WindowSounds<'_>,
        window: WindowId,
        config: &Config,
    ) -> Vec<PressAction> {
        let Some(window_entry) = compositor
            .all_windows()
            .find(|window_entry| window_entry.id == window)
        else {
            return Vec::new();
        };
        slot_press_actions(window_entry, &self.extras(window_entry, sounds, config))
    }

    fn extras(
        &self,
        window_entry: &workspace_window_snapshot::WinEntry,
        sounds: WindowSounds<'_>,
        config: &Config,
    ) -> Extras {
        let process_extras = match window_entry.pid {
            WindowPid::Reported(pid) => process_extras(pid, sounds),
            WindowPid::Unreported => Extras::default(),
        };
        let active_extras = match &window_entry.caption {
            WindowCaption::FirefoxTab { tab, .. } => {
                process_extras.reported_by_tab(tab, self.download_line)
            }
            WindowCaption::TerminalShell(_)
            | WindowCaption::BrowserTab { .. }
            | WindowCaption::EditorFile(_)
            | WindowCaption::MailFolder(_)
            | WindowCaption::Titled(_)
            | WindowCaption::Untitled => match &window_entry.app_id {
                WindowAppId::Reported(app_id) if !is_firefox(app_id) => {
                    let launcher_entry = self.launcher.app_entry(app_id);
                    Extras {
                        progress: match self.jobs.app_progress(app_id) {
                            LauncherProgress::Hidden => launcher_entry.progress,
                            job_progress @ LauncherProgress::Shown(_) => job_progress,
                        },
                        count: launcher_entry.count,
                        launcher_urgency: launcher_entry.urgency,
                        ..process_extras
                    }
                }
                WindowAppId::Reported(_) | WindowAppId::Unreported => process_extras,
            },
        };
        match config.window_list.activity_indicators {
            ElementVisibility::Shown => active_extras,
            ElementVisibility::Hidden => Extras {
                captures: active_extras.captures,
                launcher_urgency: active_extras.launcher_urgency,
                ..Extras::default()
            },
        }
    }
}
