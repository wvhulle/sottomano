mod expansion_state;
mod iced_transition_backport;
mod keyed_point_drift;
mod uniform_alpha_fade;
pub use expansion_state::ExpansionState;
pub use iced_transition_backport::{Program, Transition, transition};
pub use keyed_point_drift::KeyedPointDrifts;
pub use uniform_alpha_fade::fade_toward_color;
mod axis_reveal;
pub(crate) use axis_reveal::clip_cursor;
pub use axis_reveal::{Reveal, reveal};
mod sliding_pane_swap;
pub use sliding_pane_swap::{
    DepartingPane, SlidingPaneSwap, SwapPane, slide_band_geometry::SlideBand, sliding_pane_swap,
};
mod motion_state;
pub(crate) use motion_state::combined_motion;
pub use motion_state::{MotionState, eased_animation};
mod redraw_clock;
pub(crate) use redraw_clock::RedrawClock;
