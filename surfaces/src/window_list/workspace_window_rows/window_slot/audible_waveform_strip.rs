use corredo::{
    gauges::audio_waveform_strip,
    theming::{primary_weak_color, warning_color},
};
use iced::{Element, alignment::Vertical};
use sottomano_app_integration::browser::firefox::tab_details::CaptureActivity;
use sottomano_system_readings::media_playback_audio::pipewire_audio::WindowAudio;
use sottomano_toml_config::screen_edges::Position;

use super::WindowSlot;
use crate::window_list::workspace_window_rows::{
    WindowListInteraction,
    slot_extras::{ProcessSpectra, WindowSound},
};

impl WindowSlot<'_> {
    pub(super) fn waveform_strip<'view>(&self) -> Option<Element<'view, WindowListInteraction>> {
        let WindowSound::Tracked(WindowAudio::Audible) = self.extras.audio else {
            return None;
        };
        let ProcessSpectra::Captured(process_spectra) = self.extras.spectra else {
            return None;
        };
        let opacity = self.opacity;
        let screen_edge = match self.slot_context.edge {
            Position::Top => Vertical::Top,
            Position::Bottom | Position::Left => Vertical::Bottom,
        };
        Some(
            audio_waveform_strip(
                process_spectra.playback.bands,
                move |theme| primary_weak_color(theme).scale_alpha(opacity),
                screen_edge,
            )
            .into(),
        )
    }

    pub(super) fn recording_strip<'view>(&self) -> Option<Element<'view, WindowListInteraction>> {
        if self.extras.captures.microphone == CaptureActivity::Idle {
            return None;
        }
        let ProcessSpectra::Captured(process_spectra) = self.extras.spectra else {
            return None;
        };
        let opacity = self.opacity;
        let away_from_screen_edge = match self.slot_context.edge {
            Position::Top => Vertical::Bottom,
            Position::Bottom | Position::Left => Vertical::Top,
        };
        Some(
            audio_waveform_strip(
                process_spectra.recording.bands,
                move |theme| warning_color(theme).scale_alpha(opacity),
                away_from_screen_edge,
            )
            .into(),
        )
    }
}
