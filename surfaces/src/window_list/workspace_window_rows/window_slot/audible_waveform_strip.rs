use corredo::{
    gauges::audio_waveform_strip,
    theming::{primary_weak_color, warning_color},
};
use iced::{Element, alignment::Vertical};
use sottomano_system_readings::media_playback_audio::pipewire_audio::WindowAudio;
use sottomano_toml_config::screen_edges::Position;

use super::WindowSlot;
use crate::window_list::workspace_window_rows::{
    WindowListInteraction,
    slot_extras::{WaveformSpectrum, WindowSound},
};

impl WindowSlot<'_> {
    pub(super) fn waveform_strip<'view>(&self) -> Option<Element<'view, WindowListInteraction>> {
        let WindowSound::Tracked(WindowAudio::Audible) = self.extras.audio else {
            return None;
        };
        let WaveformSpectrum::Captured(window_spectrum) = self.extras.spectrum else {
            return None;
        };
        let opacity = self.opacity;
        let screen_edge = match self.slot_context.edge {
            Position::Top => Vertical::Top,
            Position::Bottom | Position::Left => Vertical::Bottom,
        };
        Some(
            audio_waveform_strip(
                window_spectrum.bands,
                move |theme| primary_weak_color(theme).scale_alpha(opacity),
                screen_edge,
            )
            .into(),
        )
    }

    pub(super) fn recording_strip<'view>(&self) -> Option<Element<'view, WindowListInteraction>> {
        let WaveformSpectrum::Captured(recording_spectrum) = self.extras.recording_spectrum else {
            return None;
        };
        let opacity = self.opacity;
        let away_from_screen_edge = match self.slot_context.edge {
            Position::Top => Vertical::Bottom,
            Position::Bottom | Position::Left => Vertical::Top,
        };
        Some(
            audio_waveform_strip(
                recording_spectrum.bands,
                move |theme| warning_color(theme).scale_alpha(opacity),
                away_from_screen_edge,
            )
            .into(),
        )
    }
}
