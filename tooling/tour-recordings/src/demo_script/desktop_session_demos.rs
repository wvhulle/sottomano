use std::time::Duration;

use sottomano_surfaces::hover_cards::HoverTarget;
use sottomano_widget_scenes::{scenes::desktop_session_scenes, script_steps::Step};

use crate::demo_script::{Demo, StillMoment};

pub(super) const BOTTOM_FIREFOX_WINDOWS: Demo = Demo {
    name: "bottom_firefox_windows",
    scene: &desktop_session_scenes::BOTTOM_FIREFOX_WINDOWS,
    script: &[
        Step::Hover(HoverTarget::Window(
            desktop_session_scenes::VIDEO_CALL_WINDOW,
        )),
        Step::RestFor(Duration::from_millis(2500)),
        Step::Hover(HoverTarget::Window(
            desktop_session_scenes::DOWNLOADING_WINDOW,
        )),
        Step::RestFor(Duration::from_millis(2500)),
    ],
    still_moment: StillMoment::EndState,
};

pub(super) const TOAST_ARRIVAL: Demo = Demo {
    name: "toast_arrival",
    scene: &desktop_session_scenes::TOAST_ARRIVAL,
    script: &[
        Step::HoverText(desktop_session_scenes::ARRIVAL_SUMMARY),
        Step::RestFor(Duration::from_millis(3500)),
    ],
    still_moment: StillMoment::BeforeFinalStep,
};
