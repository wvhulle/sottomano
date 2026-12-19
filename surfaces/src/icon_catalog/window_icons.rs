use iced::Element;
use iced_controller_diagram::ControllerArtwork;
use sottomano_app_integration::window_caption::{IconCandidate, WindowCaption};
use sottomano_system_readings::{
    desktop_windows_apps::{desktop_entries::DesktopEntries, workspace_window_snapshot},
    theme_icons::icon_requests::{app_icon_request, window_theme_icon_request},
};
use sottomano_toml_config::Config;

use crate::icon_catalog::{
    drawable_icon_catalog::{IconCatalog, IconLookup},
    favicons::Favicons,
};

#[derive(Clone, Copy)]
pub struct WindowAssets<'assets> {
    pub icon_catalog: &'assets IconCatalog,
    pub desktop_entries: &'assets DesktopEntries,
    pub favicons: &'assets Favicons,
    pub controller_artwork: &'assets ControllerArtwork,
}

impl<'assets> WindowAssets<'assets> {
    #[must_use]
    pub fn icon_for(
        &self,
        window_entry: &workspace_window_snapshot::WinEntry,
    ) -> IconLookup<'assets> {
        resolved_window_icon(self.icon_catalog, window_entry)
    }
}

#[must_use]
pub fn window_icon<'view, Message: 'view>(
    favicons: &Favicons,
    caption: &WindowCaption,
    icon: IconLookup<'_>,
    side: f32,
    config: &Config,
) -> Element<'view, Message> {
    if let Some(favicon) = caption
        .favicon_key()
        .and_then(|key| favicons.cached.get(key))
    {
        return favicon.view(side);
    }
    icon.view(side, config)
}

#[must_use]
pub fn resolved_window_icon<'assets>(
    icon_catalog: &'assets IconCatalog,
    window_entry: &workspace_window_snapshot::WinEntry,
) -> IconLookup<'assets> {
    window_entry
        .icon_candidates()
        .into_iter()
        .map(|candidate| {
            let request = match candidate {
                IconCandidate::Theme(icon_name) => window_theme_icon_request(&icon_name),
                IconCandidate::AppId(app_id) => app_icon_request(&app_id),
            };
            icon_catalog.drawable_icon(&request)
        })
        .fold(IconLookup::Missing, |found, candidate| {
            match (found, candidate) {
                (IconLookup::Drawable(icon), _) | (_, IconLookup::Drawable(icon)) => {
                    IconLookup::Drawable(icon)
                }
                (IconLookup::Pending, _) | (_, IconLookup::Pending) => IconLookup::Pending,
                (IconLookup::Missing, IconLookup::Missing) => IconLookup::Missing,
            }
        })
}
