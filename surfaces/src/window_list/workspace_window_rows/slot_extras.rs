use std::iter::once;

use sottomano_app_integration::{
    browser::firefox::{page_details::DeviceCaptures, page_reports::TabSound},
    window_caption::{WindowCaption, WindowLabel},
};
use sottomano_compositor_model::compositor_window_facts::{
    Urgency, WindowFocus, WindowPid, WindowTiling,
};
use sottomano_ctl::browser_page_reports::TabMuting;
use sottomano_system_readings::{
    desktop_windows_apps::{
        unity_launcher_badges::{LauncherCount, LauncherProgress},
        workspace_window_snapshot,
    },
    media_playback_audio::pipewire_audio::{WindowAudio, WindowSpectrum},
};

use super::{AudioToggleTarget, WindowListInteraction};
use crate::{
    desktop_panels::panel_slot_drag::SlotClick,
    hover_cards::{Gesture, MouseGesture, PressAction},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WindowSound {
    Untracked,
    Tracked(WindowAudio),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum WaveformSpectrum {
    Captured(WindowSpectrum),
    Uncaptured,
}

#[derive(Clone, Copy)]
pub(super) struct Extras {
    pub(super) audio: WindowSound,
    pub(super) spectrum: WaveformSpectrum,
    pub(super) recording_spectrum: WaveformSpectrum,
    pub(super) captures: DeviceCaptures,
    pub(super) progress: LauncherProgress,
    pub(super) count: LauncherCount,
    pub(super) launcher_urgency: Urgency,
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
    if let WindowCaption::Labelled(WindowLabel::FirefoxTab {
        page: reported_page,
        ..
    }) = &window_entry.caption
    {
        return Some(AudioToggleTarget::BrowserTab {
            browser_pid: reported_page.browser_pid,
            tab_id: reported_page.tab_id,
            muting: match reported_page.sound {
                TabSound::Muted => TabMuting::Unmute,
                TabSound::Silent | TabSound::Audible => TabMuting::Mute,
            },
        });
    }
    match window_entry.pid {
        WindowPid::Reported(pid) => Some(AudioToggleTarget::WindowProcess(pid)),
        WindowPid::Unreported => None,
    }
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

pub(super) fn slot_press_actions(
    window_entry: &workspace_window_snapshot::WinEntry,
    extras: &Extras,
) -> Vec<PressAction> {
    once(PressAction::from(&slot_click_gesture(window_entry)))
        .chain(
            audio_gestures(window_entry, extras)
                .iter()
                .map(PressAction::from),
        )
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TilePress {
    TogglesMaximize,
    FocusesWindow,
}
