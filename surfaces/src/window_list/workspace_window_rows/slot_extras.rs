use std::iter::once;

use sottomano_app_integration::{
    browser::firefox::{
        firefox_tabs::{FirefoxTab, TabSound},
        tab_details::{CaptureActivity, DeviceCaptures, PageDownloads},
    },
    window_caption::WindowCaption,
};
use sottomano_bus_contract::browser_page_reports::TabCommand;
use sottomano_compositor_model::compositor_window_facts::{
    Urgency, WindowFocus, WindowPid, WindowTiling,
};
use sottomano_system_readings::{
    desktop_windows_apps::{
        unity_launcher_badges::{LauncherCount, LauncherProgress},
        workspace_window_snapshot,
    },
    media_playback_audio::pipewire_audio::{
        CapturedMedium, ProcessId, WindowAudio, WindowCapture, WindowSpectra,
    },
    v4l2_camera_holders,
};

use super::{AudioToggleTarget, TabCommandTarget, WindowListInteraction};
use crate::{
    desktop_panels::panel_slot_drag::SlotClick,
    hover_cards::{Gesture, MouseGesture, PressAction},
    window_list::{WindowDownloadLine, window_sounds::WindowSounds},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WindowSound {
    Untracked,
    Tracked(WindowAudio),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ProcessSpectra {
    Captured(WindowSpectra),
    Uncaptured,
}

#[derive(Clone, Copy)]
pub(super) struct Extras {
    pub(super) audio: WindowSound,
    pub(super) spectra: ProcessSpectra,
    pub(super) captures: DeviceCaptures,
    pub(super) progress: LauncherProgress,
    pub(super) count: LauncherCount,
    pub(super) launcher_urgency: Urgency,
}

impl Default for Extras {
    fn default() -> Self {
        Extras {
            audio: WindowSound::Untracked,
            spectra: ProcessSpectra::Uncaptured,
            captures: DeviceCaptures::default(),
            progress: LauncherProgress::Hidden,
            count: LauncherCount::Hidden,
            launcher_urgency: Urgency::NotUrgent,
        }
    }
}

impl Extras {
    pub(super) fn reported_by_tab(
        self,
        firefox_tab: &FirefoxTab,
        download_line: WindowDownloadLine,
    ) -> Self {
        Extras {
            audio: WindowSound::Tracked(match firefox_tab.sound {
                TabSound::Silent => WindowAudio::Silent,
                TabSound::Audible => WindowAudio::Audible,
                TabSound::Muted => WindowAudio::Muted,
            }),
            captures: firefox_tab.captures,
            progress: match download_line {
                WindowDownloadLine::Shown => match firefox_tab.downloads {
                    PageDownloads::Sized(sized_downloads) => LauncherProgress::Shown(
                        f32::from(sized_downloads.received_per_mille()) / 1000.0,
                    ),
                    PageDownloads::Idle | PageDownloads::Unsized { .. } => LauncherProgress::Hidden,
                },
                WindowDownloadLine::Hidden => LauncherProgress::Hidden,
            },
            ..self
        }
    }
}

pub(super) fn process_extras(process: ProcessId, sounds: WindowSounds<'_>) -> Extras {
    let Some(graph) = sounds.graph.get() else {
        return Extras::default();
    };
    let window_capture = match sounds.camera_holders.get() {
        Some(camera_holders) => {
            v4l2_camera_holders::process_captures(graph, camera_holders, process)
        }
        None => graph.process_captures(process),
    };
    Extras {
        audio: graph
            .process_audio(process)
            .map_or(WindowSound::Untracked, WindowSound::Tracked),
        spectra: graph
            .process_spectra(process)
            .map_or(ProcessSpectra::Uncaptured, ProcessSpectra::Captured),
        captures: device_captures(&window_capture),
        ..Extras::default()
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

pub(super) fn entry_tile_press(window_entry: &workspace_window_snapshot::WinEntry) -> TilePress {
    match (window_entry.focus, window_entry.layout.tiling) {
        (WindowFocus::Focused, WindowTiling::Tiled) => TilePress::TogglesMaximize,
        (WindowFocus::Focused, WindowTiling::Floating) | (WindowFocus::Unfocused, _) => {
            TilePress::FocusesWindow
        }
    }
}

pub(super) fn audio_toggle_target(
    window_entry: &workspace_window_snapshot::WinEntry,
    extras: &Extras,
) -> Option<AudioToggleTarget> {
    if extras.audio == WindowSound::Untracked {
        return None;
    }
    let WindowPid::Reported(pid) = window_entry.pid else {
        return None;
    };
    if let WindowCaption::FirefoxTab {
        tab: firefox_tab, ..
    } = &window_entry.caption
    {
        return Some(AudioToggleTarget::BrowserTab(TabCommandTarget {
            browser_pid: pid,
            tab_id: firefox_tab.tab_id,
            command: match firefox_tab.sound {
                TabSound::Muted => TabCommand::Unmute,
                TabSound::Silent | TabSound::Audible => TabCommand::Mute,
            },
        }));
    }
    Some(AudioToggleTarget::WindowProcess(pid))
}

pub(super) fn slot_click_gesture(
    window_entry: &workspace_window_snapshot::WinEntry,
) -> Gesture<SlotClick> {
    match entry_tile_press(window_entry) {
        TilePress::TogglesMaximize => Gesture::new(
            MouseGesture::LeftClick,
            "maximize or restore",
            SlotClick::MaximizeColumn,
        ),
        TilePress::FocusesWindow => Gesture::new(
            MouseGesture::LeftClick,
            "focus the window",
            SlotClick::FocusWindow(window_entry.id),
        ),
    }
}

pub(super) fn audio_gestures(
    window_entry: &workspace_window_snapshot::WinEntry,
    extras: &Extras,
) -> Vec<Gesture<WindowListInteraction>> {
    audio_toggle_target(window_entry, extras)
        .map(|toggle_target| {
            Gesture::new(
                MouseGesture::MiddleClick,
                "mute or unmute its audio",
                WindowListInteraction::ToggleAudio(toggle_target),
            )
        })
        .into_iter()
        .collect()
}

pub(super) fn tab_gestures(
    window_entry: &workspace_window_snapshot::WinEntry,
) -> Vec<Gesture<WindowListInteraction>> {
    let WindowPid::Reported(pid) = window_entry.pid else {
        return Vec::new();
    };
    let WindowCaption::FirefoxTab {
        tab: firefox_tab, ..
    } = &window_entry.caption
    else {
        return Vec::new();
    };
    vec![Gesture::new(
        MouseGesture::RightClick,
        "reload the tab",
        WindowListInteraction::CommandTab(TabCommandTarget {
            browser_pid: pid,
            tab_id: firefox_tab.tab_id,
            command: TabCommand::Reload,
        }),
    )]
}

pub(super) fn slot_press_actions(
    window_entry: &workspace_window_snapshot::WinEntry,
    extras: &Extras,
) -> Vec<PressAction> {
    once(PressAction::from(&slot_click_gesture(window_entry)))
        .chain(
            audio_gestures(window_entry, extras)
                .iter()
                .chain(tab_gestures(window_entry).iter())
                .map(PressAction::from),
        )
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TilePress {
    TogglesMaximize,
    FocusesWindow,
}
