use std::any::Any;

pub type PublishedRegions = Vec<Box<dyn Any>>;

pub type RegionsUnpublished<Regions> = fn(&Regions) -> PublishedRegions;

#[must_use]
pub fn regions_unpublished<Regions>(_regions: &Regions) -> PublishedRegions {
    Vec::new()
}
