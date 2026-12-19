use iced_widget::core::{Point, Size, svg::Handle};

use crate::{
    controller_model::ControllerModel,
    diagram_anchor::{DiagramAnchor, DiagramButton, DiagramStick},
};

const DUALSENSE_SVG: &[u8] = include_bytes!("../assets/dualsense_front.svg");
const XBOX_SERIES_SVG: &[u8] = include_bytes!("../assets/xbox_series_front.svg");
const SWITCH_PRO_SVG: &[u8] = include_bytes!("../assets/switch_pro_front.svg");
const STEAM_CONTROLLER_SVG: &[u8] = include_bytes!("../assets/steam_controller_front.svg");

#[derive(Debug, Clone)]
pub struct ControllerArtwork {
    dualsense: Handle,
    xbox_series: Handle,
    switch_pro: Handle,
    steam_controller: Handle,
}

impl ControllerArtwork {
    #[must_use]
    pub fn decoded() -> Self {
        Self {
            dualsense: Handle::from_memory(DUALSENSE_SVG),
            xbox_series: Handle::from_memory(XBOX_SERIES_SVG),
            switch_pro: Handle::from_memory(SWITCH_PRO_SVG),
            steam_controller: Handle::from_memory(STEAM_CONTROLLER_SVG),
        }
    }

    pub(crate) fn front_view(&self, model: ControllerModel) -> &Handle {
        match model {
            ControllerModel::DualSense => &self.dualsense,
            ControllerModel::XboxSeries => &self.xbox_series,
            ControllerModel::SwitchPro => &self.switch_pro,
            ControllerModel::SteamController => &self.steam_controller,
        }
    }
}

pub(crate) const fn body_size(model: ControllerModel) -> Size {
    match model {
        ControllerModel::DualSense => Size::new(2058.7, 1144.9),
        ControllerModel::XboxSeries => Size::new(1534.7, 954.0),
        ControllerModel::SwitchPro => Size::new(1584.1, 1151.0),
        ControllerModel::SteamController => Size::new(1590.0, 1110.0),
    }
}

pub(crate) const fn anchor_point(model: ControllerModel, anchor: DiagramAnchor) -> Point {
    match model {
        ControllerModel::DualSense => dualsense_anchor(anchor),
        ControllerModel::XboxSeries => xbox_series_anchor(anchor),
        ControllerModel::SwitchPro => switch_pro_anchor(anchor),
        ControllerModel::SteamController => steam_controller_anchor(anchor),
    }
}

const fn dualsense_anchor(anchor: DiagramAnchor) -> Point {
    match anchor {
        DiagramAnchor::Button(button) => match button {
            DiagramButton::South => Point::new(1688.0, 729.0),
            DiagramButton::East => Point::new(1848.0, 598.0),
            DiagramButton::West => Point::new(1537.0, 604.0),
            DiagramButton::North => Point::new(1697.0, 472.0),
            DiagramButton::Back => Point::new(529.0, 402.0),
            DiagramButton::Guide => Point::new(1034.0, 804.0),
            DiagramButton::Start => Point::new(1532.0, 402.0),
            DiagramButton::LeftStick => Point::new(692.0, 890.0),
            DiagramButton::RightStick => Point::new(1368.0, 891.0),
            DiagramButton::LeftShoulder => Point::new(367.0, 206.0),
            DiagramButton::RightShoulder => Point::new(1692.0, 206.0),
            DiagramButton::LeftTrigger => Point::new(380.0, 60.0),
            DiagramButton::RightTrigger => Point::new(1679.0, 60.0),
            DiagramButton::DpadUp => Point::new(366.0, 519.0),
            DiagramButton::DpadDown => Point::new(367.0, 686.0),
            DiagramButton::DpadLeft => Point::new(263.0, 603.0),
            DiagramButton::DpadRight => Point::new(470.0, 603.0),
        },
        DiagramAnchor::Stick(DiagramStick::Left) => Point::new(692.0, 890.0),
        DiagramAnchor::Stick(DiagramStick::Right) => Point::new(1368.0, 891.0),
    }
}

const fn xbox_series_anchor(anchor: DiagramAnchor) -> Point {
    match anchor {
        DiagramAnchor::Button(button) => match button {
            DiagramButton::South => Point::new(1178.0, 514.0),
            DiagramButton::East => Point::new(1287.0, 407.0),
            DiagramButton::West => Point::new(1071.0, 418.0),
            DiagramButton::North => Point::new(1182.0, 311.0),
            DiagramButton::Back => Point::new(650.0, 420.0),
            DiagramButton::Guide => Point::new(767.0, 266.0),
            DiagramButton::Start => Point::new(884.0, 420.0),
            DiagramButton::LeftStick => Point::new(352.0, 443.0),
            DiagramButton::RightStick => Point::new(976.0, 671.0),
            DiagramButton::LeftShoulder => Point::new(300.0, 150.0),
            DiagramButton::RightShoulder => Point::new(1235.0, 150.0),
            DiagramButton::LeftTrigger => Point::new(306.0, 50.0),
            DiagramButton::RightTrigger => Point::new(1216.0, 50.0),
            DiagramButton::DpadUp => Point::new(558.0, 595.0),
            DiagramButton::DpadDown => Point::new(558.0, 725.0),
            DiagramButton::DpadLeft => Point::new(475.0, 660.0),
            DiagramButton::DpadRight => Point::new(640.0, 660.0),
        },
        DiagramAnchor::Stick(DiagramStick::Left) => Point::new(352.0, 443.0),
        DiagramAnchor::Stick(DiagramStick::Right) => Point::new(976.0, 671.0),
    }
}

const fn switch_pro_anchor(anchor: DiagramAnchor) -> Point {
    match anchor {
        DiagramAnchor::Button(button) => match button {
            DiagramButton::South => Point::new(1208.0, 476.0),
            DiagramButton::East => Point::new(1332.0, 368.0),
            DiagramButton::West => Point::new(1085.0, 368.0),
            DiagramButton::North => Point::new(1208.0, 258.0),
            DiagramButton::Back => Point::new(598.0, 248.0),
            DiagramButton::Guide => Point::new(903.0, 367.0),
            DiagramButton::Start => Point::new(986.0, 248.0),
            DiagramButton::LeftStick => Point::new(356.0, 367.0),
            DiagramButton::RightStick => Point::new(998.0, 587.0),
            DiagramButton::LeftShoulder => Point::new(372.0, 120.0),
            DiagramButton::RightShoulder => Point::new(1211.0, 120.0),
            DiagramButton::LeftTrigger => Point::new(362.0, 40.0),
            DiagramButton::RightTrigger => Point::new(1221.0, 40.0),
            DiagramButton::DpadUp => Point::new(550.0, 510.0),
            DiagramButton::DpadDown => Point::new(550.0, 665.0),
            DiagramButton::DpadLeft => Point::new(470.0, 587.0),
            DiagramButton::DpadRight => Point::new(630.0, 587.0),
        },
        DiagramAnchor::Stick(DiagramStick::Left) => Point::new(356.0, 367.0),
        DiagramAnchor::Stick(DiagramStick::Right) => Point::new(998.0, 587.0),
    }
}

const fn steam_controller_anchor(anchor: DiagramAnchor) -> Point {
    match anchor {
        DiagramAnchor::Button(button) => match button {
            DiagramButton::South => Point::new(1283.0, 350.0),
            DiagramButton::East => Point::new(1376.0, 257.0),
            DiagramButton::West => Point::new(1191.0, 257.0),
            DiagramButton::North => Point::new(1283.0, 165.0),
            DiagramButton::Back => Point::new(510.0, 143.0),
            DiagramButton::Guide => Point::new(793.0, 257.0),
            DiagramButton::Start => Point::new(1077.0, 143.0),
            DiagramButton::LeftStick => Point::new(563.0, 372.0),
            DiagramButton::RightStick => Point::new(1023.0, 372.0),
            DiagramButton::LeftShoulder => Point::new(320.0, 55.0),
            DiagramButton::RightShoulder => Point::new(1270.0, 55.0),
            DiagramButton::LeftTrigger => Point::new(300.0, 12.0),
            DiagramButton::RightTrigger => Point::new(1290.0, 12.0),
            DiagramButton::DpadUp => Point::new(303.0, 180.0),
            DiagramButton::DpadDown => Point::new(303.0, 335.0),
            DiagramButton::DpadLeft => Point::new(225.0, 257.0),
            DiagramButton::DpadRight => Point::new(381.0, 257.0),
        },
        DiagramAnchor::Stick(DiagramStick::Left) => Point::new(563.0, 372.0),
        DiagramAnchor::Stick(DiagramStick::Right) => Point::new(1023.0, 372.0),
    }
}
