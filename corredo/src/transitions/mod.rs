mod expand_transition;
mod uniform_alpha_fade;
pub use expand_transition::{ExpansionState, expand_transition};
pub use uniform_alpha_fade::fade_toward_color;
mod axis_reveal;
pub(crate) use axis_reveal::clip_cursor;
pub use axis_reveal::{Reveal, reveal};
mod sliding_pane_swap;
pub use sliding_pane_swap::{
    DepartingPane, SlidingPaneSwap, SwapPane, slide_band_geometry::SlideBand, sliding_pane_swap,
};
mod motion_state;
pub use motion_state::MotionState;
pub(crate) use motion_state::{combined_motion, eased_animation};
mod redraw_clock;
pub(crate) use redraw_clock::RedrawClock;
