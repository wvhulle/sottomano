mod waveform_primitive;

use iced::{
    Color, Element, Event, Length, Rectangle, Size, Theme,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget,
        layout::{Limits, Node},
        renderer,
        widget::{Tree, tree},
    },
    alignment::Vertical,
    mouse::Cursor,
    time::Instant,
    window,
};
use iced_wgpu::primitive::Renderer as _;

use self::waveform_primitive::WaveformPrimitive;
use crate::transitions::RedrawClock;

pub const WAVEFORM_BANDS: usize = 12;
const _: () = assert!(
    WAVEFORM_BANDS == 12,
    "the waveform shader reads three vec4 band slots"
);

const BAND_EASING_SECONDS: f32 = 0.09;
const LONGEST_FRAME_SECONDS: f32 = 0.1;
const SETTLED_LEVEL: f32 = 0.004;
const ELAPSED_WRAP_SECONDS: f32 = 600.0;

pub struct AudioWaveformStrip<ColorOf> {
    bands: [f32; WAVEFORM_BANDS],
    color: ColorOf,
    anchored_edge: Vertical,
}

#[must_use]
pub fn audio_waveform_strip<ColorOf: Fn(&Theme) -> Color>(
    bands: [f32; WAVEFORM_BANDS],
    color: ColorOf,
    anchored_edge: Vertical,
) -> AudioWaveformStrip<ColorOf> {
    AudioWaveformStrip {
        bands,
        color,
        anchored_edge,
    }
}

struct WaveMotion {
    redraw_clock: RedrawClock,
    shown_bands: [f32; WAVEFORM_BANDS],
    elapsed_seconds: f32,
}

impl WaveMotion {
    fn advance(&mut self, now: Instant, target_bands: &[f32; WAVEFORM_BANDS]) {
        let frame_seconds = match self.redraw_clock {
            RedrawClock::FrameAt(previous_frame) => now
                .checked_duration_since(previous_frame)
                .map_or(0.0, |frame_duration| frame_duration.as_secs_f32())
                .min(LONGEST_FRAME_SECONDS),
            RedrawClock::AwaitingFirstFrame => 0.0,
        };
        self.redraw_clock = RedrawClock::FrameAt(now);
        self.elapsed_seconds = (self.elapsed_seconds + frame_seconds) % ELAPSED_WRAP_SECONDS;
        let approach = 1.0 - (-frame_seconds / BAND_EASING_SECONDS).exp();
        for (shown_band, target_band) in self.shown_bands.iter_mut().zip(target_bands) {
            *shown_band += (target_band - *shown_band) * approach;
        }
    }

    fn settled_on(&mut self, target_bands: &[f32; WAVEFORM_BANDS]) -> bool {
        let settled = self
            .shown_bands
            .iter()
            .zip(target_bands)
            .all(|(shown_band, target_band)| (shown_band - target_band).abs() < SETTLED_LEVEL);
        let silent = target_bands.iter().all(|target_band| *target_band <= 0.0);
        if settled && silent {
            self.shown_bands = *target_bands;
        }
        settled && silent
    }

    fn audible(&self) -> bool {
        self.shown_bands.iter().any(|shown_band| *shown_band > 0.0)
    }
}

impl<'view, Message: 'view, ColorOf: Fn(&Theme) -> Color + 'view> From<AudioWaveformStrip<ColorOf>>
    for Element<'view, Message>
{
    fn from(waveform_strip: AudioWaveformStrip<ColorOf>) -> Self {
        Element::new(waveform_strip)
    }
}

impl<Message, ColorOf: Fn(&Theme) -> Color> Widget<Message, Theme, iced::Renderer>
    for AudioWaveformStrip<ColorOf>
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<WaveMotion>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(WaveMotion {
            redraw_clock: RedrawClock::AwaitingFirstFrame,
            shown_bands: [0.0; WAVEFORM_BANDS],
            elapsed_seconds: 0.0,
        })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &iced::Renderer, limits: &Limits) -> Node {
        Node::new(limits.resolve(Length::Fill, Length::Fill, Size::ZERO))
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: Cursor,
        _viewport: &Rectangle,
    ) {
        let wave_motion = tree.state.downcast_ref::<WaveMotion>();
        let bounds = layout.bounds();
        if !wave_motion.audible() || bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        let color = (self.color)(theme);
        if matches!(renderer, iced::Renderer::Primary(_)) {
            renderer.draw_primitive(
                bounds,
                WaveformPrimitive::new(
                    wave_motion.shown_bands,
                    color,
                    wave_motion.elapsed_seconds,
                    self.anchored_edge,
                ),
            );
        } else {
            let loudness = wave_motion.shown_bands.iter().sum::<f32>() / WAVEFORM_BANDS as f32;
            let fill_height = bounds.height * loudness.clamp(0.0, 1.0);
            let fill_top = match self.anchored_edge {
                Vertical::Top => bounds.y,
                Vertical::Center => bounds.center_y() - fill_height / 2.0,
                Vertical::Bottom => bounds.y + bounds.height - fill_height,
            };
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        y: fill_top,
                        height: fill_height,
                        ..bounds
                    },
                    ..renderer::Quad::default()
                },
                color,
            );
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _layout: Layout<'_>,
        _cursor: Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else {
            return;
        };
        let wave_motion = tree.state.downcast_mut::<WaveMotion>();
        wave_motion.advance(*now, &self.bands);
        if !wave_motion.settled_on(&self.bands) {
            shell.request_redraw();
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
#[expect(
    clippy::disallowed_methods,
    reason = "an animation test needs a real starting instant"
)]
mod tests {
    use iced::time::Duration;

    use super::*;

    fn resting_motion() -> WaveMotion {
        WaveMotion {
            redraw_clock: RedrawClock::AwaitingFirstFrame,
            shown_bands: [0.0; WAVEFORM_BANDS],
            elapsed_seconds: 0.0,
        }
    }

    #[test]
    fn bands_ease_toward_the_target_instead_of_jumping() {
        let start = Instant::now();
        let mut wave_motion = resting_motion();
        let loud_bands = [1.0; WAVEFORM_BANDS];
        wave_motion.advance(start, &loud_bands);
        assert_eq!(wave_motion.shown_bands, [0.0; WAVEFORM_BANDS]);

        wave_motion.advance(start + Duration::from_millis(16), &loud_bands);
        assert!(wave_motion.shown_bands[0] > 0.0);
        assert!(wave_motion.shown_bands[0] < 0.5);
        assert!(!wave_motion.settled_on(&loud_bands));
    }

    #[test]
    fn redraws_stop_once_silence_has_faded_out() {
        let start = Instant::now();
        let mut wave_motion = WaveMotion {
            shown_bands: [0.8; WAVEFORM_BANDS],
            ..resting_motion()
        };
        let silent_bands = [0.0; WAVEFORM_BANDS];
        wave_motion.advance(start, &silent_bands);
        assert!(!wave_motion.settled_on(&silent_bands));

        let mut frame_at = start;
        for _ in 0..60 {
            frame_at += Duration::from_millis(16);
            wave_motion.advance(frame_at, &silent_bands);
        }
        assert!(wave_motion.settled_on(&silent_bands));
        assert!(!wave_motion.audible());
    }

    #[test]
    fn a_steady_tone_keeps_the_wave_moving() {
        let start = Instant::now();
        let mut wave_motion = WaveMotion {
            shown_bands: [0.5; WAVEFORM_BANDS],
            ..resting_motion()
        };
        let steady_bands = [0.5; WAVEFORM_BANDS];
        wave_motion.advance(start, &steady_bands);
        assert!(!wave_motion.settled_on(&steady_bands));
    }
}
