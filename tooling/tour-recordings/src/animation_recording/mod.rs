use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::{Config, screen_edges::Position};
use sottomano_widget_scenes::scripted_session::{
    FrameWatcher, RenderedFrame, SCALE_FACTOR, ScriptedSession,
};

use crate::{
    RECORDING_EXTENSION, RECORDINGS_DIRECTORY, RecordedScheme,
    animation_recording::frame_content_crop::{
        CapturedFrame, ContentCrop, FrameContent, FrameSize, PanelBand, encode_animation,
    },
    demo_script::{Demo, StillMoment},
    recording_still::{encode_still, still_path},
};

mod frame_content_crop;

const PANEL_SHADOW_REACH_PX: f32 = 24.0;

struct FrameRecorder {
    background: [u8; 4],
    canvas: FrameSize,
    panel_band: PanelBand,
    frames: Vec<CapturedFrame>,
    last_observed_at: Instant,
}

impl FrameRecorder {
    fn newest_frame_position(&self) -> usize {
        self.frames
            .len()
            .checked_sub(1)
            .expect("the opening rest captures at least one frame")
    }
}

impl FrameWatcher for FrameRecorder {
    fn frame_advanced(&mut self, mut rendered_frame: RenderedFrame<'_>) {
        self.last_observed_at = rendered_frame.clock.instant;
        let (content, panel_band_column) = FrameContent::differing_from(
            self.background,
            straight_alpha_pixels(&rendered_frame.screenshot()),
            self.canvas,
            &self.panel_band,
        );
        if self.frames.last().is_none_or(|previous| {
            previous.content != content || previous.panel_band_column != panel_band_column
        }) {
            self.frames.push(CapturedFrame {
                content,
                panel_band_column,
                captured_at: rendered_frame.clock.instant,
            });
        }
    }
}

fn straight_alpha_pixels(premultiplied_rgba: &[u8]) -> Vec<u8> {
    premultiplied_rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| {
            let alpha = u16::from(pixel[3]);
            let straight_channel = |premultiplied_channel: u8| match alpha {
                0 => 0,
                _ => u8::try_from(
                    ((u16::from(premultiplied_channel) * 255 + alpha / 2) / alpha).min(255),
                )
                .expect("the channel is capped at a byte"),
            };
            [
                straight_channel(pixel[0]),
                straight_channel(pixel[1]),
                straight_channel(pixel[2]),
                pixel[3],
            ]
        })
        .collect()
}

fn panel_band_rows(demo: &Demo, start: Clock, config: &Config, canvas: FrameSize) -> PanelBand {
    let band_height =
        ((config.desktop_panels.height + PANEL_SHADOW_REACH_PX) * SCALE_FACTOR).round() as u32;
    let canvas_height = u32::from(canvas.height);
    let rows = match (demo.scene.group)(config, start).position() {
        Position::Top => 0..band_height,
        Position::Bottom => {
            canvas_height
                .checked_sub(band_height)
                .expect("the panel band fits the canvas")..canvas_height
        }
        Position::Left => 0..0,
    };
    PanelBand { rows }
}

pub fn record(demo: &'static Demo, start: Clock, scheme: RecordedScheme, output_root: &Path) {
    let mut unwatched = ScriptedSession::start(demo.scene, start, scheme.into());
    let margin_pixels = (unwatched.config.theme.spacing.group_gap * SCALE_FACTOR).round() as u16;
    let canvas = FrameSize::from(unwatched.canvas);
    let middle_right = (usize::from(canvas.height) / 2 * usize::from(canvas.width)
        + usize::from(canvas.width)
        - 1)
        * 4;
    let background: [u8; 4] = straight_alpha_pixels(&unwatched.screenshot())
        [middle_right..middle_right + 4]
        .try_into()
        .expect("a pixel has four channels");
    let panel_band = panel_band_rows(demo, start, &unwatched.config, canvas);
    let mut session = unwatched.watched_by(FrameRecorder {
        background,
        canvas,
        panel_band: panel_band.clone(),
        frames: Vec::new(),
        last_observed_at: start.instant,
    });
    session.rest();
    let still_position = match demo.still_moment {
        StillMoment::EndState => {
            demo.script.iter().for_each(|step| session.perform(step));
            session.hold_end_state();
            session.watcher.newest_frame_position()
        }
        StillMoment::BeforeFinalStep => {
            let (final_step, earlier_steps) = demo
                .script
                .split_last()
                .expect("a demo script holds at least one step");
            earlier_steps.iter().for_each(|step| session.perform(step));
            let still_position = session.watcher.newest_frame_position();
            session.perform(final_step);
            session.hold_end_state();
            still_position
        }
    };
    session.press_away();
    let FrameRecorder {
        frames,
        last_observed_at,
        ..
    } = session.watcher;
    let crop = ContentCrop::around_content(&frames, canvas, background, margin_pixels, panel_band);
    let animation = animation_path(output_root, demo.name, scheme);
    fs::create_dir_all(
        output_root
            .join(RECORDINGS_DIRECTORY)
            .join(scheme.directory_name()),
    )
    .expect("recordings directory is creatable");
    encode_animation(&frames, last_observed_at, &crop, &animation);
    encode_still(
        &crop.crop(&frames[still_position]),
        u32::from(crop.size.width),
        u32::from(crop.size.height),
        &still_path(output_root, demo.name, scheme),
    );
}

pub(crate) fn animation_path(
    output_root: &Path,
    demo_name: &str,
    scheme: RecordedScheme,
) -> PathBuf {
    output_root
        .join(RECORDINGS_DIRECTORY)
        .join(scheme.directory_name())
        .join(format!("{demo_name}.{RECORDING_EXTENSION}"))
}
