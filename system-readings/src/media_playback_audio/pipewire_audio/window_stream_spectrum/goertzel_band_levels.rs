use std::{array, f32::consts::TAU};

use super::{SPECTRUM_BANDS, WindowSpectrum};

pub(super) const SAMPLE_RATE: u32 = 48_000;
pub(super) const ANALYSIS_SAMPLES: usize = 1024;
const LOWEST_BAND_HZ: f32 = 60.0;
const HIGHEST_BAND_HZ: f32 = 12_000.0;
const QUIETEST_DECIBELS: f32 = -66.0;
const LOUDEST_DECIBELS: f32 = -6.0;
const LEVEL_STEPS: f32 = 24.0;

pub(super) struct RecentSamples {
    samples: [f32; ANALYSIS_SAMPLES],
    hann_weights: [f32; ANALYSIS_SAMPLES],
    next_write: usize,
}

impl RecentSamples {
    pub(super) fn silent() -> Self {
        Self {
            samples: [0.0; ANALYSIS_SAMPLES],
            hann_weights: array::from_fn(|sample_index| {
                0.5 - 0.5 * (TAU * sample_index as f32 / ANALYSIS_SAMPLES as f32).cos()
            }),
            next_write: 0,
        }
    }

    pub(super) fn extend(&mut self, incoming_samples: impl IntoIterator<Item = f32>) {
        for sample in incoming_samples {
            self.samples[self.next_write] = sample;
            self.next_write = (self.next_write + 1) % ANALYSIS_SAMPLES;
        }
    }

    pub(super) fn spectrum(&self) -> WindowSpectrum {
        let chronological_samples = self.samples[self.next_write..]
            .iter()
            .chain(&self.samples[..self.next_write]);
        let windowed_samples: Vec<f32> = chronological_samples
            .zip(&self.hann_weights)
            .map(|(sample, weight)| sample * weight)
            .collect();
        WindowSpectrum {
            bands: array::from_fn(|band_index| {
                quantized_level(perceptual_level(band_amplitude(
                    &windowed_samples,
                    band_frequency(band_index),
                )))
            }),
        }
    }
}

pub(super) fn band_frequency(band_index: usize) -> f32 {
    let band_position = band_index as f32 / (SPECTRUM_BANDS - 1) as f32;
    LOWEST_BAND_HZ * (HIGHEST_BAND_HZ / LOWEST_BAND_HZ).powf(band_position)
}

fn band_amplitude(windowed_samples: &[f32], frequency: f32) -> f32 {
    let coefficient = 2.0 * (TAU * frequency / SAMPLE_RATE as f32).cos();
    let (latest_state, earlier_state) = windowed_samples.iter().fold(
        (0.0_f32, 0.0_f32),
        |(latest_state, earlier_state), sample| {
            (
                sample + coefficient * latest_state - earlier_state,
                latest_state,
            )
        },
    );
    let power = latest_state * latest_state + earlier_state * earlier_state
        - coefficient * latest_state * earlier_state;
    power.max(0.0).sqrt() / (ANALYSIS_SAMPLES as f32 / 4.0)
}

fn perceptual_level(amplitude: f32) -> f32 {
    if amplitude <= 0.0 {
        return 0.0;
    }
    let decibels = 20.0 * amplitude.log10();
    ((decibels - QUIETEST_DECIBELS) / (LOUDEST_DECIBELS - QUIETEST_DECIBELS)).clamp(0.0, 1.0)
}

fn quantized_level(level: f32) -> f32 {
    (level * LEVEL_STEPS).round() / LEVEL_STEPS
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use std::iter;

    use super::*;

    fn sine_samples(frequency: f32, amplitude: f32) -> impl Iterator<Item = f32> {
        (0..ANALYSIS_SAMPLES).map(move |sample_index| {
            amplitude * (TAU * frequency * sample_index as f32 / SAMPLE_RATE as f32).sin()
        })
    }

    #[test]
    fn silence_has_no_band_energy() {
        assert_eq!(
            RecentSamples::silent().spectrum(),
            WindowSpectrum::default()
        );
    }

    #[test]
    fn a_tone_lights_its_own_band_and_not_distant_ones() {
        let tone_band = 8;
        let mut recent_samples = RecentSamples::silent();
        recent_samples.extend(sine_samples(band_frequency(tone_band), 0.5));
        let spectrum = recent_samples.spectrum();
        assert!(spectrum.bands[tone_band] > 0.9);
        assert_eq!(spectrum.bands[tone_band - 5], 0.0);
        assert_eq!(
            spectrum.bands[SPECTRUM_BANDS - 1].min(spectrum.bands[0]),
            0.0
        );
    }

    #[test]
    fn the_ring_keeps_only_the_latest_window() {
        let mut recent_samples = RecentSamples::silent();
        recent_samples.extend(sine_samples(band_frequency(6), 0.5));
        recent_samples.extend(iter::repeat_n(0.0, ANALYSIS_SAMPLES));
        assert_eq!(recent_samples.spectrum(), WindowSpectrum::default());
    }
}
