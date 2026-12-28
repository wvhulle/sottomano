use sottomano_widget_scenes::{scenes::Scene, script_steps::Step};

#[cfg(test)]
mod demo_script_tests;
mod desktop_session_demos;
mod guided_tour_demos;
mod indicator_group_demos;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StillMoment {
    EndState,
    BeforeFinalStep,
}

pub struct Demo {
    pub name: &'static str,
    pub scene: &'static Scene,
    pub script: &'static [Step],
    pub still_moment: StillMoment,
}

pub const DEMOS: &[Demo] = &[
    guided_tour_demos::TOUR_HARDWARE,
    indicator_group_demos::APPEARANCE_LOOKS,
    desktop_session_demos::BOTTOM_FIREFOX_WINDOWS,
    desktop_session_demos::TOAST_ARRIVAL,
];
