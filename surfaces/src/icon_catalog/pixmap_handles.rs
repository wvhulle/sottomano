use std::sync::Arc;

use ::image::RgbaImage;

use crate::icon_catalog::icon_handle::IconHandle;

#[derive(Debug, Clone, PartialEq)]
struct ConvertedPixmap {
    pixels: Arc<RgbaImage>,
    handle: IconHandle,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PixmapHandles {
    converted: Vec<ConvertedPixmap>,
}

impl PixmapHandles {
    #[must_use]
    pub fn refreshed<'pixmaps>(
        &self,
        pixmaps: impl IntoIterator<Item = &'pixmaps Arc<RgbaImage>>,
    ) -> Self {
        Self {
            converted: pixmaps
                .into_iter()
                .map(|pixels| ConvertedPixmap {
                    pixels: pixels.clone(),
                    handle: self.pixmap_handle(pixels),
                })
                .collect(),
        }
    }

    #[must_use]
    pub fn pixmap_handle(&self, pixels: &Arc<RgbaImage>) -> IconHandle {
        self.converted
            .iter()
            .find(|converted| Arc::ptr_eq(&converted.pixels, pixels))
            .or_else(|| {
                self.converted
                    .iter()
                    .find(|converted| converted.pixels.as_ref() == pixels.as_ref())
            })
            .map_or_else(
                || IconHandle::from(pixels.as_ref()),
                |converted| converted.handle.clone(),
            )
    }
}
