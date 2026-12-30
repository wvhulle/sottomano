use std::mem;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOutcome {
    Accepted,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceTracking {
    FollowingSource,
    AwaitingSource,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DragWrites {
    #[default]
    WhileDragging,
    OnRelease,
}

#[derive(Debug, Default)]
pub struct SyncedValue {
    drag_writes: DragWrites,
    pub reported_value: f32,
    pub user_request: UserRequest,
}

#[derive(Debug, Clone, Copy, Default)]
pub enum UserRequest {
    #[default]
    FollowingSource,
    Requested {
        requested_value: f32,
        pointer_grip: PointerGrip,
        write_progress: WriteProgress,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerGrip {
    Dragging,
    Released,
}

#[derive(Debug, Clone, Copy)]
pub enum WriteProgress {
    Unsent,
    InFlight { written_value: f32 },
    Accepted { written_value: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SourceLag {
    CaughtUp,
    LaggingAt(f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RequestProgress {
    Reached,
    Approaching,
    Departed,
}

#[derive(Debug, Clone, Copy)]
struct SourceMovement {
    previous_value: f32,
    reported_value: f32,
}

impl SourceMovement {
    fn progress_towards(self, requested_value: f32, step: f32) -> RequestProgress {
        let approach_start = self.previous_value.min(requested_value);
        let approach_end = self.previous_value.max(requested_value);
        if within_half_step(self.reported_value, requested_value, step) {
            RequestProgress::Reached
        } else if self.reported_value <= approach_start - step
            || self.reported_value >= approach_end + step
        {
            RequestProgress::Departed
        } else {
            RequestProgress::Approaching
        }
    }
}

impl UserRequest {
    #[must_use]
    pub fn requested_value(&self) -> Option<f32> {
        match self {
            Self::FollowingSource => None,
            Self::Requested {
                requested_value, ..
            } => Some(*requested_value),
        }
    }

    fn write_progress(&self) -> WriteProgress {
        match self {
            Self::FollowingSource => WriteProgress::Unsent,
            Self::Requested { write_progress, .. } => *write_progress,
        }
    }
}

impl SyncedValue {
    #[must_use]
    pub fn writing_on_release() -> Self {
        Self {
            drag_writes: DragWrites::OnRelease,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn shown_value(&self) -> f32 {
        self.user_request
            .requested_value()
            .unwrap_or(self.reported_value)
    }

    #[must_use]
    pub fn source_lag(&self, step: f32) -> SourceLag {
        if within_half_step(self.reported_value, self.shown_value(), step) {
            SourceLag::CaughtUp
        } else {
            SourceLag::LaggingAt(self.reported_value)
        }
    }

    #[must_use]
    pub fn source_tracking(&self) -> SourceTracking {
        match self.user_request {
            UserRequest::FollowingSource => SourceTracking::FollowingSource,
            UserRequest::Requested { .. } => SourceTracking::AwaitingSource,
        }
    }

    #[must_use = "perform the write and report it via `level_write_finished`"]
    pub fn drag_moved_to(&mut self, requested_value: f32) -> Option<f32> {
        self.user_request = UserRequest::Requested {
            requested_value,
            pointer_grip: PointerGrip::Dragging,
            write_progress: self.user_request.write_progress(),
        };
        match self.drag_writes {
            DragWrites::WhileDragging => self.write_requested_value(),
            DragWrites::OnRelease => None,
        }
    }

    #[must_use = "perform the write and report it via `level_write_finished`"]
    pub fn drag_ended(&mut self, step: f32) -> Option<f32> {
        if let UserRequest::Requested { pointer_grip, .. } = &mut self.user_request {
            *pointer_grip = PointerGrip::Released;
        }
        let release_write = self.write_requested_value();
        if release_write.is_none() {
            self.settle_request(self.reported_value, step);
        }
        release_write
    }

    #[must_use = "perform the write and report it via `level_write_finished`"]
    pub fn scrolled_to(&mut self, scrolled_value: f32) -> Option<f32> {
        match &mut self.user_request {
            UserRequest::Requested {
                requested_value, ..
            } => *requested_value = scrolled_value,
            UserRequest::FollowingSource if same_level(scrolled_value, self.reported_value) => {
                return None;
            }
            UserRequest::FollowingSource => {
                self.user_request = UserRequest::Requested {
                    requested_value: scrolled_value,
                    pointer_grip: PointerGrip::Released,
                    write_progress: WriteProgress::Unsent,
                };
            }
        }
        self.write_requested_value()
    }

    #[must_use = "perform the write and report it via `level_write_finished`"]
    pub fn level_write_finished(
        &mut self,
        finished_value: f32,
        write_outcome: WriteOutcome,
    ) -> Option<f32> {
        let UserRequest::Requested {
            requested_value,
            pointer_grip,
            write_progress,
        } = &mut self.user_request
        else {
            return None;
        };
        let WriteProgress::InFlight { written_value } = *write_progress else {
            return None;
        };
        if !same_level(written_value, finished_value) {
            return None;
        }
        *write_progress = match write_outcome {
            WriteOutcome::Accepted => WriteProgress::Accepted { written_value },
            WriteOutcome::Rejected => WriteProgress::Unsent,
        };
        if !same_level(*requested_value, written_value) {
            return self.write_requested_value();
        }
        match (write_outcome, pointer_grip) {
            (WriteOutcome::Rejected, PointerGrip::Released) => self.abandon_request(),
            (WriteOutcome::Rejected, PointerGrip::Dragging) | (WriteOutcome::Accepted, _) => {}
        }
        None
    }

    pub fn source_reported(&mut self, reported_value: f32, step: f32) {
        let previous_value = mem::replace(&mut self.reported_value, reported_value);
        self.settle_request(previous_value, step);
    }

    pub fn abandon_request(&mut self) {
        self.user_request = UserRequest::FollowingSource;
    }

    fn settle_request(&mut self, previous_value: f32, step: f32) {
        let UserRequest::Requested {
            requested_value,
            pointer_grip: PointerGrip::Released,
            write_progress,
        } = self.user_request
        else {
            return;
        };
        let request_progress = SourceMovement {
            previous_value,
            reported_value: self.reported_value,
        }
        .progress_towards(requested_value, step);
        let request_ended = match write_progress {
            WriteProgress::Unsent => request_progress == RequestProgress::Reached,
            WriteProgress::InFlight { written_value } => {
                request_progress == RequestProgress::Reached
                    && same_level(written_value, requested_value)
            }
            WriteProgress::Accepted { .. } => request_progress != RequestProgress::Approaching,
        };
        if request_ended {
            self.abandon_request();
        }
    }

    fn write_requested_value(&mut self) -> Option<f32> {
        let UserRequest::Requested {
            requested_value,
            write_progress,
            ..
        } = &mut self.user_request
        else {
            return None;
        };
        let last_known_value = match *write_progress {
            WriteProgress::InFlight { .. } => return None,
            WriteProgress::Unsent => self.reported_value,
            WriteProgress::Accepted { written_value } => written_value,
        };
        if same_level(*requested_value, last_known_value) {
            return None;
        }
        *write_progress = WriteProgress::InFlight {
            written_value: *requested_value,
        };
        Some(*requested_value)
    }
}

fn within_half_step(reported_value: f32, requested_value: f32, step: f32) -> bool {
    (reported_value - requested_value).abs() <= step / 2.0
}

#[expect(
    clippy::float_cmp,
    reason = "a written level comes back unchanged when its write finishes"
)]
fn same_level(first_level: f32, second_level: f32) -> bool {
    first_level == second_level
}
