use sottomano_widget_scenes::{scenes::Scene, script_steps::Step};

#[cfg(test)]
mod demo_script_tests;
mod desktop_session_demos;
mod guided_tour_demos;
mod indicator_group_demos;

pub struct Demo {
    pub name: &'static str,
    pub scene: &'static Scene,
    pub script: &'static [Step],
}

pub const DEMOS: &[Demo] = &[
    guided_tour_demos::TOUR_HARDWARE,
    guided_tour_demos::TOUR_NETWORK,
    guided_tour_demos::TOUR_AGENDA,
    guided_tour_demos::TOUR_DISPLAY,
    guided_tour_demos::TOUR_MEDIA,
    guided_tour_demos::TOUR_VIRTUALIZATION,
    guided_tour_demos::TOUR_SERVICES,
    guided_tour_demos::TOUR_SESSION,
    guided_tour_demos::TOUR_GAMING,
    guided_tour_demos::MENU_BAR_INLINE,
    indicator_group_demos::APP_LAUNCHER_FREQUENT,
    indicator_group_demos::APPEARANCE_LOOKS,
    desktop_session_demos::BOTTOM_WORKSPACES,
    desktop_session_demos::BOTTOM_FIREFOX_WINDOWS,
    desktop_session_demos::TOAST_ARRIVAL,
];
