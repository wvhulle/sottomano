use std::sync::Arc;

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

use corredo::transitions::{DepartingPane, SwapPane, sliding_pane_swap};
use iced::{Element, Subscription, widget::container};
use slot_extras::{Extras, WaveformSpectrum, WindowSound, slot_press_actions};
use sottomano_app_integration::{
    browser::firefox::{
        firefox_tabs::TabSound,
        tab_details::{CaptureActivity, DeviceCaptures, PageDownloads},
    },
    window_caption::WindowCaption,
};
use sottomano_compositor_model::compositor_window_facts::{Urgency, WindowAppId, WindowPid};
use sottomano_panel_proxy::browser_page_reports::{BrowserTabId, TabCommand};
use sottomano_system_readings::{
    desktop_windows_apps::{
        kde_job_view_progress::{self, JobProgress},
        nix_package_facts::{Error as NixFactsError, NixPackageFacts},
        process_tree_inspection::{Error as ProcessError, Inspection, Process},
        unity_launcher_badges::{self, LauncherCount, LauncherEntries, LauncherProgress},
        workspace_window_snapshot,
    },
    media_playback_audio::pipewire_audio::{CapturedMedium, ProcessId, WindowAudio, WindowCapture},
    v4l2_camera_holders,
};
use sottomano_toml_config::{Config, element_visibility::ElementVisibility};
use window_process_hover::ProcessHover;
use workspace_slide_tracking::{
    DepartingWorkspace, OutputWorkspaces, panel_slide_band, workspace_index,
};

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
        WindowRowLayout, WindowTitleLength, process_tree::Folding, window_sounds::WindowSounds,
    },
};

fn maximum_window_title_width_px(config: &Config) -> f32 {
    config
        .output_windows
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
    ProcessTreeScanned(Result<Arc<Process>, ProcessError>),
    ProcessInspected(Box<Result<Arc<Inspection>, ProcessError>>),
    PackageFactsRead(Box<Result<Arc<NixPackageFacts>, NixFactsError>>),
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
                self.process_tree.receive_polled(fetched, clock);
                Action::None
            }
            WindowListMessage::ProcessInspected(fetched) => {
                self.inspection.receive_read_once(*fetched);
                Action::None
            }
            WindowListMessage::PackageFactsRead(fetched) => {
                self.package_facts.receive_polled(*fetched, clock);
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
        }
    }

    #[must_use]
    pub fn view<'view>(
        &'view self,
        compositor: &workspace_window_snapshot::Snapshot,
        icons: WindowAssets<'view>,
        sounds: WindowSounds<'_>,
        output: &str,
        slot_context: PanelSlotContext<'_>,
    ) -> Option<Element<'view, WindowListInteraction>> {
        let workspace = shown_workspace(compositor, output, &slot_context.drag)?;
        let arriving = SwapPane {
            identity: workspace,
            slide_order: workspace_index(compositor, output, workspace),
            content: self.workspace_row(compositor, icons, sounds, workspace, slot_context),
        };
        let departing =
            match self.departing_workspace(output, workspace, slot_context.clock.instant) {
                DepartingWorkspace::SlidingAway {
                    departed,
                    slide_progress,
                } if window_source_workspace(&slot_context.drag).is_none() => {
                    DepartingPane::Departing {
                        pane: SwapPane {
                            identity: departed.workspace_id,
                            slide_order: departed.workspace_index,
                            content: self.workspace_row(
                                compositor,
                                icons,
                                sounds,
                                departed.workspace_id,
                                slot_context,
                            ),
                        },
                        slide_progress,
                    }
                }
                DepartingWorkspace::SlidingAway { .. } | DepartingWorkspace::Absent => {
                    DepartingPane::Absent
                }
            };
        if compositor.windows_on_workspace(workspace).is_empty()
            && matches!(departing, DepartingPane::Absent)
        {
            return None;
        }
        Some(
            sliding_pane_swap(arriving, departing)
                .faded_into(slot_context.panel_frame_style)
                .sliding_within(panel_slide_band(slot_context))
                .into(),
        )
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
        let window_config = &config.output_windows;
        let app_id = match &window_entry.app_id {
            WindowAppId::Reported(app_id) => Some(app_id.as_str()),
            WindowAppId::Unreported => None,
        };
        let launcher = app_id.and_then(|app_id| self.launcher.by_app.get(app_id));
        let job_percent = app_id.and_then(|app_id| self.jobs.get(app_id));
        let process_audio = match window_entry.pid {
            WindowPid::Reported(pid) => sounds
                .graph
                .get()
                .and_then(|graph| graph.process_audio(pid))
                .map_or(WindowSound::Untracked, WindowSound::Tracked),
            WindowPid::Unreported => WindowSound::Untracked,
        };
        let process_spectra = match window_entry.pid {
            WindowPid::Reported(pid) => sounds
                .graph
                .get()
                .and_then(|graph| graph.process_spectra(pid)),
            WindowPid::Unreported => None,
        };
        let process_spectrum = process_spectra.map_or(WaveformSpectrum::Uncaptured, |spectra| {
            WaveformSpectrum::Captured(spectra.playback)
        });
        let captures = match &window_entry.caption {
            WindowCaption::FirefoxTab {
                tab: firefox_tab, ..
            } => firefox_tab.captures,
            WindowCaption::TerminalShell(_)
            | WindowCaption::BrowserTab { .. }
            | WindowCaption::EditorFile(_)
            | WindowCaption::MailFolder(_)
            | WindowCaption::Titled(_)
            | WindowCaption::Untitled => match window_entry.pid {
                WindowPid::Reported(pid) => {
                    sounds
                        .graph
                        .get()
                        .map_or_else(DeviceCaptures::default, |graph| {
                            device_captures(&match sounds.camera_holders.get() {
                                Some(camera_holders) => v4l2_camera_holders::process_captures(
                                    graph,
                                    camera_holders,
                                    pid,
                                ),
                                None => graph.process_captures(pid),
                            })
                        })
                }
                WindowPid::Unreported => DeviceCaptures::default(),
            },
        };
        let recording_spectrum = if window_config.audio_waveform == ElementVisibility::Shown
            && captures.microphone == CaptureActivity::Capturing
            && let Some(spectra) = process_spectra
        {
            WaveformSpectrum::Captured(spectra.recording)
        } else {
            WaveformSpectrum::Uncaptured
        };
        let audio = match window_config.audio_indicator {
            ElementVisibility::Hidden => WindowSound::Untracked,
            ElementVisibility::Shown => match &window_entry.caption {
                WindowCaption::FirefoxTab {
                    tab: firefox_tab, ..
                } => WindowSound::Tracked(match firefox_tab.sound {
                    TabSound::Silent => WindowAudio::Silent,
                    TabSound::Audible => WindowAudio::Audible,
                    TabSound::Muted => WindowAudio::Muted,
                }),
                WindowCaption::TerminalShell(_)
                | WindowCaption::BrowserTab { .. }
                | WindowCaption::EditorFile(_)
                | WindowCaption::MailFolder(_)
                | WindowCaption::Titled(_)
                | WindowCaption::Untitled => process_audio,
            },
        };
        let spectrum = match window_config.audio_waveform {
            ElementVisibility::Hidden => WaveformSpectrum::Uncaptured,
            ElementVisibility::Shown => match &window_entry.caption {
                WindowCaption::FirefoxTab {
                    tab: firefox_tab, ..
                } if firefox_tab.sound != TabSound::Audible => WaveformSpectrum::Uncaptured,
                WindowCaption::FirefoxTab { .. }
                | WindowCaption::TerminalShell(_)
                | WindowCaption::BrowserTab { .. }
                | WindowCaption::EditorFile(_)
                | WindowCaption::MailFolder(_)
                | WindowCaption::Titled(_)
                | WindowCaption::Untitled => process_spectrum,
            },
        };
        let progress = if window_config.progress == ElementVisibility::Hidden {
            LauncherProgress::Hidden
        } else if let WindowCaption::FirefoxTab {
            tab: firefox_tab, ..
        } = &window_entry.caption
            && let PageDownloads::Sized(sized_downloads) = firefox_tab.downloads
        {
            LauncherProgress::Shown(f32::from(sized_downloads.received_per_mille()) / 1000.0)
        } else if let Some(percent) = job_percent {
            LauncherProgress::Shown(f32::from(percent) / 100.0)
        } else {
            launcher.map_or(LauncherProgress::Hidden, |entry| entry.progress)
        };
        let count = match window_config.count_badge {
            ElementVisibility::Shown => launcher.map_or(LauncherCount::Hidden, |entry| entry.count),
            ElementVisibility::Hidden => LauncherCount::Hidden,
        };
        Extras {
            audio,
            spectrum,
            recording_spectrum,
            captures,
            progress,
            count,
            launcher_urgency: launcher.map_or(Urgency::NotUrgent, |entry| entry.urgency),
        }
    }
}

fn device_captures(window_capture: &WindowCapture) -> DeviceCaptures {
    let activity = |captured_medium| {
        if window_capture
            .captures
            .iter()
            .any(|app_capture| app_capture.medium == captured_medium)
        {
            CaptureActivity::Capturing
        } else {
            CaptureActivity::Idle
        }
    };
    DeviceCaptures {
        camera: activity(CapturedMedium::Camera),
        microphone: activity(CapturedMedium::Microphone),
        screen: activity(CapturedMedium::Screen),
    }
}
