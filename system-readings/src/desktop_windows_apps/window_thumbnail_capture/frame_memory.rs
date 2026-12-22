use std::{fs::File, io, os::fd::OwnedFd};

use image::{ImageBuffer, Pixel, Rgba, RgbaImage, imageops, math::Rect};
use memmap2::Mmap;
use rustix::fs::{MemfdFlags, memfd_create};
use wayrs_client::protocol::wl_shm;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FrameExtent {
    pub(super) width: u32,
    pub(super) height: u32,
}

impl FrameExtent {
    pub(super) fn stride(self) -> u32 {
        self.width * u32::from(Rgba::<u8>::CHANNEL_COUNT)
    }

    pub(super) fn byte_length(self) -> u32 {
        self.stride() * self.height
    }
}

type MappedWindowPixels = ImageBuffer<Rgba<u8>, Mmap>;

#[derive(Debug)]
pub(super) struct FrameMemory {
    pub(super) shared_file: File,
    pub(super) extent: FrameExtent,
    pub(super) shm_format: wl_shm::Format,
}

impl FrameMemory {
    pub(super) fn allocated(extent: FrameExtent, shm_format: wl_shm::Format) -> io::Result<Self> {
        let shared_file = File::from(memfd_create("window-thumbnail", MemfdFlags::CLOEXEC)?);
        shared_file.set_len(u64::from(extent.byte_length()))?;
        Ok(Self {
            shared_file,
            extent,
            shm_format,
        })
    }

    pub(super) fn pool_descriptor(&self) -> io::Result<OwnedFd> {
        Ok(OwnedFd::from(self.shared_file.try_clone()?))
    }

    pub(super) fn downscaled_pixels(&self, preview_scale: f32) -> io::Result<RgbaImage> {
        let mapped_bytes = unsafe { Mmap::map(&self.shared_file) }?;
        let window_pixels =
            MappedWindowPixels::from_raw(self.extent.width, self.extent.height, mapped_bytes)
                .expect("the shared buffer holds width times height pixels");
        let window_opaque = self.shm_format == wl_shm::Format::Xrgb8888;
        let full_region = Rect {
            x: 0,
            y: 0,
            width: self.extent.width,
            height: self.extent.height,
        };
        let drawn_region = if window_opaque {
            full_region
        } else {
            drawn_pixel_region(&window_pixels).unwrap_or(full_region)
        };
        let scaled_side =
            |captured_side: u32| ((captured_side as f32 * preview_scale).round() as u32).max(1);
        let mut downscaled = imageops::thumbnail(
            &*imageops::crop_imm(
                &window_pixels,
                drawn_region.x,
                drawn_region.y,
                drawn_region.width,
                drawn_region.height,
            ),
            scaled_side(drawn_region.width),
            scaled_side(drawn_region.height),
        );
        downscaled.pixels_mut().for_each(|pixel| {
            let [blue, green, red, captured_alpha] = pixel.0;
            let alpha = if window_opaque {
                u8::MAX
            } else {
                captured_alpha
            };
            let [red, green, blue] =
                [red, green, blue].map(|channel| straight_alpha_channel(channel, alpha));
            *pixel = Rgba([red, green, blue, alpha]);
        });
        Ok(downscaled)
    }
}

fn drawn_pixel_region(window_pixels: &MappedWindowPixels) -> Option<Rect> {
    let (width, height) = window_pixels.dimensions();
    let pixel_drawn = |column, row| window_pixels.get_pixel(column, row).0[3] > 0;
    let row_drawn = |row: &u32| (0..width).any(|column| pixel_drawn(column, *row));
    let top = (0..height).find(row_drawn)?;
    let bottom = (top..height).rfind(row_drawn)?;
    let column_drawn = |column: &u32| (top..=bottom).any(|row| pixel_drawn(*column, row));
    let left = (0..width).find(column_drawn)?;
    let right = (left..width).rfind(column_drawn)?;
    Some(Rect {
        x: left,
        y: top,
        width: right - left + 1,
        height: bottom - top + 1,
    })
}

fn straight_alpha_channel(premultiplied_channel: u8, alpha: u8) -> u8 {
    if alpha == 0 {
        return 0;
    }
    let straight_channel = u16::from(premultiplied_channel) * u16::from(u8::MAX) / u16::from(alpha);
    straight_channel.min(u16::from(u8::MAX)) as u8
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::FileExt;

    use super::*;

    fn captured_window(shm_format: wl_shm::Format) -> RgbaImage {
        let extent = FrameExtent {
            width: 6,
            height: 5,
        };
        let captured_pixels = RgbaImage::from_fn(extent.width, extent.height, |column, row| {
            if (1..5).contains(&column) && (1..4).contains(&row) {
                Rgba([0, 50, 100, 128])
            } else {
                Rgba([0; 4])
            }
        });
        let frame_memory = FrameMemory::allocated(extent, shm_format).unwrap();
        frame_memory
            .shared_file
            .write_all_at(&captured_pixels, 0)
            .unwrap();
        frame_memory.downscaled_pixels(1.0).unwrap()
    }

    #[test]
    fn transparent_margin_is_trimmed_and_colors_lose_premultiplication() {
        let window_pixels = captured_window(wl_shm::Format::Argb8888);
        assert_eq!(window_pixels.dimensions(), (4, 3));
        assert!(
            window_pixels
                .pixels()
                .all(|pixel| pixel.0 == [199, 99, 0, 128])
        );
    }

    #[test]
    fn capture_without_alpha_keeps_its_full_extent() {
        let window_pixels = captured_window(wl_shm::Format::Xrgb8888);
        assert_eq!(window_pixels.dimensions(), (6, 5));
        assert!(window_pixels.pixels().all(|pixel| pixel.0[3] == u8::MAX));
    }
}
