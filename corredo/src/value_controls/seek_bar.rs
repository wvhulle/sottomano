use std::time::Duration;

use iced::{Element, mouse::ScrollDelta};

use crate::{
    press_actions::{Gesture, MouseGesture, PressAction},
    selection_scroll::wheel_step_direction,
    value_controls::{
        inline_slider,
        synced_value::{SourceLag, SyncedValue, ValueWrite},
    },
};

const SCROLL_SEEK_STEP: Duration = Duration::from_secs(5);
const DRAG_STEP_SECONDS: f32 = 1.0;
const ARRIVAL_TOLERANCE: Duration = Duration::from_secs(1);
const ARRIVAL_STEP_SECONDS: f32 = 2.0;

#[derive(Debug, Clone, Copy)]
pub enum SeekMessage {
    Drag(f32),
    Release,
    Scroll(ScrollDelta),
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackTimeline<PlaybackSession> {
    pub progress: PlaybackProgress,
    pub session: PlaybackSession,
    pub seek_acceptance: SeekAcceptance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackProgress {
    Untimed,
    Timed { played: Duration, length: Duration },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeekAcceptance {
    Accepted,
    Refused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SeekSession<PlaybackSession> {
    NoSeek,
    SeekingIn(PlaybackSession),
}

#[derive(Debug)]
pub struct SeekBar<PlaybackSession> {
    synced_position: SyncedValue,
    seek_session: SeekSession<PlaybackSession>,
    scroll_accumulated: f32,
}

impl<PlaybackSession> Default for SeekBar<PlaybackSession> {
    fn default() -> Self {
        Self {
            synced_position: SyncedValue::writing_on_release(),
            seek_session: SeekSession::NoSeek,
            scroll_accumulated: 0.0,
        }
    }
}

impl<PlaybackSession: Clone + PartialEq> SeekBar<PlaybackSession> {
    pub fn update(
        &mut self,
        message: SeekMessage,
        timeline: &PlaybackTimeline<PlaybackSession>,
    ) -> Option<Duration> {
        match message {
            SeekMessage::Drag(seconds) => {
                let _no_write_while_dragging = self.synced_position.drag_moved_to(seconds.max(0.0));
                None
            }
            SeekMessage::Release => {
                let Some(ValueWrite::Absolute(seconds)) =
                    self.synced_position.drag_ended(ARRIVAL_STEP_SECONDS)
                else {
                    return None;
                };
                self.seek_to(seconds, timeline)
            }
            SeekMessage::Scroll(delta) => self.scrolled(delta, timeline),
            SeekMessage::Rejected => {
                self.follow_player();
                None
            }
        }
    }

    pub fn player_reported(&mut self, timeline: &PlaybackTimeline<PlaybackSession>) {
        let left_session = match &self.seek_session {
            SeekSession::SeekingIn(session) => *session != timeline.session,
            SeekSession::NoSeek => false,
        };
        match timeline.progress {
            PlaybackProgress::Timed { played, .. } if !left_session => self
                .synced_position
                .source_reported(played.as_secs_f32(), ARRIVAL_STEP_SECONDS),
            PlaybackProgress::Timed { .. } | PlaybackProgress::Untimed => self.follow_player(),
        }
    }

    fn scrolled(
        &mut self,
        delta: ScrollDelta,
        timeline: &PlaybackTimeline<PlaybackSession>,
    ) -> Option<Duration> {
        let steps = wheel_step_direction(&mut self.scroll_accumulated, delta)?;
        let PlaybackProgress::Timed { played, length } = timeline.progress else {
            return None;
        };
        let target = scrolled_position(self.shown_position(played), steps, length);
        let Some(ValueWrite::Absolute(seconds)) =
            self.synced_position.scrolled_to(target.as_secs_f32())
        else {
            return None;
        };
        self.seek_to(seconds, timeline)
    }

    fn seek_to(
        &mut self,
        seconds: f32,
        timeline: &PlaybackTimeline<PlaybackSession>,
    ) -> Option<Duration> {
        if timeline.seek_acceptance == SeekAcceptance::Refused {
            self.follow_player();
            return None;
        }
        let _seek_sent_without_confirmation = self
            .synced_position
            .absolute_write_finished(seconds, &Ok::<(), ()>(()));
        self.seek_session = SeekSession::SeekingIn(timeline.session.clone());
        Some(Duration::from_secs_f32(seconds))
    }

    fn follow_player(&mut self) {
        self.synced_position.follow_source();
        self.seek_session = SeekSession::NoSeek;
    }

    fn requested_position(&self) -> Option<Duration> {
        self.synced_position
            .user_request
            .requested_value()
            .map(Duration::from_secs_f32)
    }

    fn shown_position(&self, played: Duration) -> Duration {
        self.requested_position().unwrap_or(played)
    }

    fn lagging_position(&self, played: Duration) -> SourceLag {
        match self.requested_position() {
            Some(requested) if played.abs_diff(requested) > ARRIVAL_TOLERANCE => {
                SourceLag::LaggingAt(played.as_secs_f32())
            }
            Some(_) | None => SourceLag::CaughtUp,
        }
    }

    #[must_use]
    pub fn jump_gesture() -> Gesture<fn(f32) -> SeekMessage> {
        Gesture::new(
            MouseGesture::LeftClick,
            "jump to this point",
            SeekMessage::Drag,
        )
    }

    #[must_use]
    pub fn scroll_gesture() -> Gesture<fn(ScrollDelta) -> SeekMessage> {
        Gesture::new(MouseGesture::Scroll, "seek", SeekMessage::Scroll)
    }

    #[must_use]
    pub fn press_actions() -> Vec<PressAction> {
        vec![
            PressAction::from(&Self::jump_gesture()),
            PressAction::from(&Self::scroll_gesture()),
        ]
    }

    pub fn view<'view>(
        &self,
        icon_size_px: f32,
        stroke_width_px: f32,
        timeline: &PlaybackTimeline<PlaybackSession>,
    ) -> Option<Element<'view, SeekMessage>> {
        let PlaybackProgress::Timed { played, length } = timeline.progress else {
            return None;
        };
        let shown = self.shown_position(played);
        Some(
            inline_slider(
                0.0..=length.as_secs_f32(),
                shown.as_secs_f32(),
                Self::jump_gesture().handler,
                stroke_width_px,
            )
            .icon_size(icon_size_px)
            .lagging_behind(self.lagging_position(played))
            .step(DRAG_STEP_SECONDS)
            .on_release(SeekMessage::Release)
            .on_scroll(Self::scroll_gesture().handler)
            .into(),
        )
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "scrolling back past the start seeks to the start"
)]
fn scrolled_position(shown: Duration, steps: i64, length: Duration) -> Duration {
    let seek_distance = SCROLL_SEEK_STEP
        * u32::try_from(steps.unsigned_abs())
            .expect("a scroll gesture moves fewer than u32::MAX steps");
    if steps >= 0 {
        (shown + seek_distance).min(length)
    } else {
        shown.saturating_sub(seek_distance)
    }
}
