use corredo::popovers::{NotchedPanelRegions, PublishedRegions, SatelliteRole};
use iced::border::Radius;
use sottomano_shell_themes::layer_appearance::BackdropBlur;
use sottomano_surfaces::desktop_panels::region_reporter::{PointerInput, RegionRoles};

#[derive(Debug, Clone, Copy)]
pub struct SatelliteBlur {
    pub submenus: BackdropBlur,
    pub side_cards: BackdropBlur,
}

#[must_use]
pub fn satellite_regions(
    regions: &NotchedPanelRegions,
    satellite_blur: SatelliteBlur,
) -> PublishedRegions {
    let backdrop_blur = match regions.role {
        SatelliteRole::Submenu => satellite_blur.submenus,
        SatelliteRole::SideCard => satellite_blur.side_cards,
    };
    let surface = RegionRoles {
        pointer_input: PointerInput::PassedThrough,
        backdrop_blur,
        corner_radius: regions.surface_corners,
    }
    .published(&regions.surface_rows);
    let accepting_input = RegionRoles {
        pointer_input: PointerInput::Accepted,
        backdrop_blur: BackdropBlur::Clear,
        corner_radius: Radius::default(),
    }
    .published(&[regions.accepting_input]);
    surface.into_iter().chain(accepting_input).collect()
}
