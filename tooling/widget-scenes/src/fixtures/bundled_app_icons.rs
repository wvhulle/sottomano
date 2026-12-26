use std::path::Path;

use sottomano_surfaces::icon_catalog::{
    drawable_icon_catalog::{DrawableIcon, SeededIcon},
    icon_handle::IconHandle,
};
use sottomano_system_readings::theme_icons::icon_requests::{APP_ICON_SIDE_PX, app_icon_request};

const SHOWCASE_APP_ICONS: &str = env!("SHOWCASE_APP_ICONS");

pub fn bundled_app_icon(app_id: &str) -> SeededIcon {
    SeededIcon {
        request: app_icon_request(app_id),
        drawable_icon: DrawableIcon {
            handle: bundled_icon_handle(app_id),
            design_side_px: f32::from(APP_ICON_SIDE_PX),
        },
    }
}

pub fn bundled_icon_handle(icon_name: &str) -> IconHandle {
    IconHandle::at(&Path::new(SHOWCASE_APP_ICONS).join(format!("{icon_name}.svg")))
}
