use corredo::popovers::{NotchedPanelRegions, SatelliteRole};
use iced::{Element, border::Radius};
use sottomano_surfaces::desktop_panels::{
    region_reporter::{BackdropBlur, PointerInput, RegionRoles},
    region_translation::translated_regions,
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct SatelliteBlur {
    pub submenus: BackdropBlur,
    pub side_cards: BackdropBlur,
}

pub(crate) fn satellite_with_regions<'view, Message: 'view>(
    satellite: Element<'view, Message>,
    satellite_blur: SatelliteBlur,
) -> Element<'view, Message> {
    translated_regions(
        satellite,
        move |regions: &NotchedPanelRegions, operation| {
            let backdrop_blur = match regions.role {
                SatelliteRole::Submenu => satellite_blur.submenus,
                SatelliteRole::SideCard => satellite_blur.side_cards,
            };
            RegionRoles {
                pointer_input: PointerInput::PassedThrough,
                backdrop_blur,
                corner_radius: regions.surface_corners,
            }
            .report(&regions.surface_rows, regions.bounds, operation);
            RegionRoles {
                pointer_input: PointerInput::Accepted,
                backdrop_blur: BackdropBlur::Clear,
                corner_radius: Radius::default(),
            }
            .report(&[regions.accepting_input], regions.bounds, operation);
        },
    )
}
