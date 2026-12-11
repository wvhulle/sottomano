use std::{
    fs::File,
    io,
    os::{fd::OwnedFd, unix::fs::FileExt},
};

use image::{Pixel, Rgba, RgbaImage, imageops};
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
        let mut shared_bytes = vec![0; self.extent.byte_length() as usize];
        self.shared_file.read_exact_at(&mut shared_bytes, 0)?;
        let blue_first = RgbaImage::from_raw(self.extent.width, self.extent.height, shared_bytes)
            .expect("the shared buffer holds width times height pixels");
        let scaled_side =
            |captured_side: u32| ((captured_side as f32 * preview_scale).round() as u32).max(1);
        let mut downscaled = imageops::thumbnail(
            &blue_first,
            scaled_side(self.extent.width),
            scaled_side(self.extent.height),
        );
        downscaled.pixels_mut().for_each(|pixel| {
            let [blue, green, red, alpha] = pixel.0;
            *pixel = match self.shm_format {
                wl_shm::Format::Xrgb8888 => Rgba([red, green, blue, u8::MAX]),
                _ => Rgba([red, green, blue, alpha]),
            };
        });
        Ok(downscaled)
    }
}
