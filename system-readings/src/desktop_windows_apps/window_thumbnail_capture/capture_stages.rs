use std::mem;

use sottomano_compositor_model::compositor_ids::WindowId;
use wayrs_client::{EventCtx, protocol::wl_shm};
use wayrs_protocols::{
    ext_foreign_toplevel_list::{
        ExtForeignToplevelHandleV1, ExtForeignToplevelListV1, ext_foreign_toplevel_handle_v1,
        ext_foreign_toplevel_list_v1,
    },
    ext_image_copy_capture_v1::{
        ExtImageCopyCaptureFrameV1, ExtImageCopyCaptureSessionV1, ext_image_copy_capture_frame_v1,
        ext_image_copy_capture_session_v1,
    },
};

use super::frame_memory::{FrameExtent, FrameMemory};

pub(super) struct ListedToplevel {
    pub(super) window: WindowId,
    pub(super) handle: ExtForeignToplevelHandleV1,
}

#[derive(Clone, Copy)]
pub(super) enum BufferExtent {
    Unannounced,
    Announced(FrameExtent),
}

pub(super) enum CaptureStage {
    Negotiating {
        buffer_extent: BufferExtent,
        shm_formats: Vec<wl_shm::Format>,
    },
    Negotiated {
        extent: FrameExtent,
        shm_format: wl_shm::Format,
    },
    Capturing {
        frame: ExtImageCopyCaptureFrameV1,
        frame_memory: FrameMemory,
    },
    Captured(FrameMemory),
    Abandoned,
}

pub(super) struct PendingCapture {
    pub(super) window: WindowId,
    pub(super) session: ExtImageCopyCaptureSessionV1,
    pub(super) stage: CaptureStage,
}

#[derive(Default)]
pub(super) struct ThumbnailCaptures {
    pub(super) listed_toplevels: Vec<ListedToplevel>,
    pub(super) pending_captures: Vec<PendingCapture>,
}

const PREFERRED_SHM_FORMATS: [wl_shm::Format; 2] =
    [wl_shm::Format::Argb8888, wl_shm::Format::Xrgb8888];

pub(super) fn toplevel_listed(
    EventCtx { conn, event, .. }: EventCtx<ThumbnailCaptures, ExtForeignToplevelListV1>,
) {
    if let ext_foreign_toplevel_list_v1::Event::Toplevel(handle) = event {
        conn.set_callback_for(handle, toplevel_described);
    }
}

fn toplevel_described(
    EventCtx {
        state,
        proxy,
        event,
        ..
    }: EventCtx<ThumbnailCaptures, ExtForeignToplevelHandleV1>,
) {
    let ext_foreign_toplevel_handle_v1::Event::Identifier(identifier) = event else {
        return;
    };
    let identifier_text = match identifier.to_str() {
        Ok(identifier_text) => identifier_text,
        Err(utf8_failure) => {
            tracing::debug!(error = %utf8_failure, "toplevel identifier is not utf-8");
            return;
        }
    };
    match identifier_text.parse() {
        Ok(window) => state.listed_toplevels.push(ListedToplevel {
            window,
            handle: proxy,
        }),
        Err(parse_failure) => {
            tracing::debug!(identifier = identifier_text, error = %parse_failure, "toplevel identifier is not a window id");
        }
    }
}

pub(super) fn session_constrained(
    EventCtx {
        state,
        proxy,
        event,
        ..
    }: EventCtx<ThumbnailCaptures, ExtImageCopyCaptureSessionV1>,
) {
    let Some(capture) = state
        .pending_captures
        .iter_mut()
        .find(|capture| capture.session == proxy)
    else {
        return;
    };
    let CaptureStage::Negotiating {
        buffer_extent,
        shm_formats,
    } = &mut capture.stage
    else {
        return;
    };
    match event {
        ext_image_copy_capture_session_v1::Event::BufferSize(announced) => {
            *buffer_extent = BufferExtent::Announced(FrameExtent {
                width: announced.width,
                height: announced.height,
            });
        }
        ext_image_copy_capture_session_v1::Event::ShmFormat(shm_format) => {
            shm_formats.push(shm_format);
        }
        ext_image_copy_capture_session_v1::Event::Done => {
            let BufferExtent::Announced(extent) = *buffer_extent else {
                tracing::debug!(
                    window = %capture.window,
                    "capture session announced no buffer size"
                );
                capture.stage = CaptureStage::Abandoned;
                return;
            };
            let Some(shm_format) = PREFERRED_SHM_FORMATS
                .into_iter()
                .find(|preferred| shm_formats.contains(preferred))
            else {
                tracing::debug!(
                    window = %capture.window,
                    "capture session offers no 8-bit rgb shm format"
                );
                capture.stage = CaptureStage::Abandoned;
                return;
            };
            capture.stage = CaptureStage::Negotiated { extent, shm_format };
        }
        ext_image_copy_capture_session_v1::Event::Stopped => {
            tracing::debug!(window = %capture.window, "capture session stopped");
            capture.stage = CaptureStage::Abandoned;
        }
        _ => {}
    }
}

pub(super) fn frame_copied(
    EventCtx {
        state,
        proxy,
        event,
        ..
    }: EventCtx<ThumbnailCaptures, ExtImageCopyCaptureFrameV1>,
) {
    let Some(capture) = state.pending_captures.iter_mut().find(|capture| {
        matches!(&capture.stage, CaptureStage::Capturing { frame, .. } if *frame == proxy)
    }) else {
        return;
    };
    match event {
        ext_image_copy_capture_frame_v1::Event::Ready => {
            if let CaptureStage::Capturing { frame_memory, .. } =
                mem::replace(&mut capture.stage, CaptureStage::Abandoned)
            {
                capture.stage = CaptureStage::Captured(frame_memory);
            }
        }
        ext_image_copy_capture_frame_v1::Event::Failed(failure_reason) => {
            tracing::debug!(window = %capture.window, reason = ?failure_reason, "frame capture failed");
            capture.stage = CaptureStage::Abandoned;
        }
        _ => {}
    }
}
