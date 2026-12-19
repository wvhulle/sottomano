mod capture_stages;
mod frame_memory;

use std::{io, thread::available_parallelism, time::Duration};

use futures::{Stream, StreamExt, TryStreamExt, stream};
use image::RgbaImage;
use sottomano_compositor_model::compositor_ids::WindowId;
use tokio::{
    task::{JoinError, spawn_blocking},
    time::{error::Elapsed, timeout},
};
use wayrs_client::{Connection, protocol::WlShm};
use wayrs_protocols::{
    ext_foreign_toplevel_list::ExtForeignToplevelListV1,
    ext_image_capture_source_v1::ExtForeignToplevelImageCaptureSourceManagerV1,
    ext_image_copy_capture_v1::{ExtImageCopyCaptureManagerV1, ext_image_copy_capture_manager_v1},
};

use self::{
    capture_stages::{
        BufferExtent, CaptureStage, PendingCapture, ThumbnailCaptures, frame_copied,
        session_constrained, toplevel_listed,
    },
    frame_memory::FrameMemory,
};
use crate::system_protocol_clients::wayland_protocol_errors::WaylandProtocolError;

const CAPTURE_DEADLINE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone)]
pub struct WindowThumbnail {
    pub window: WindowId,
    pub pixels: RgbaImage,
}

struct CapturedFrame {
    window: WindowId,
    frame_memory: FrameMemory,
}

#[derive(Debug, thiserror::Error)]
pub enum ThumbnailCaptureError {
    #[error(transparent)]
    Protocol(#[from] WaylandProtocolError),
    #[error("window thumbnails took longer than {CAPTURE_DEADLINE:?}")]
    TimedOut(#[from] Elapsed),
    #[error("thumbnail shared memory: {0}")]
    SharedMemory(#[from] io::Error),
    #[error("thumbnail downscaling worker count: {0}")]
    WorkerCount(io::Error),
    #[error("thumbnail downscaling stopped: {0}")]
    Downscaling(#[from] JoinError),
}

pub fn captured_window_thumbnails(
    windows: Vec<WindowId>,
    preview_scale: f32,
) -> impl Stream<Item = Result<WindowThumbnail, ThumbnailCaptureError>> + Send {
    stream::once(async move {
        let downscaling_workers =
            available_parallelism().map_err(ThumbnailCaptureError::WorkerCount)?;
        let captured_frames = timeout(CAPTURE_DEADLINE, captured_frames(windows)).await??;
        Ok::<_, ThumbnailCaptureError>(
            stream::iter(captured_frames)
                .map(move |captured_frame| downscaled_thumbnail(captured_frame, preview_scale))
                .buffer_unordered(downscaling_workers.get()),
        )
    })
    .try_flatten()
}

async fn downscaled_thumbnail(
    captured_frame: CapturedFrame,
    preview_scale: f32,
) -> Result<WindowThumbnail, ThumbnailCaptureError> {
    let CapturedFrame {
        window,
        frame_memory,
    } = captured_frame;
    let pixels = spawn_blocking(move || frame_memory.downscaled_pixels(preview_scale)).await??;
    Ok(WindowThumbnail { window, pixels })
}

async fn captured_frames(
    windows: Vec<WindowId>,
) -> Result<Vec<CapturedFrame>, ThumbnailCaptureError> {
    let mut connection =
        Connection::<ThumbnailCaptures>::connect().map_err(WaylandProtocolError::Connect)?;
    connection
        .async_roundtrip()
        .await
        .map_err(WaylandProtocolError::Io)?;
    let unavailable =
        |protocol| move |source| WaylandProtocolError::ProtocolUnavailable { protocol, source };
    let _toplevel_list: ExtForeignToplevelListV1 = connection
        .bind_singleton_with_cb(1, toplevel_listed)
        .map_err(unavailable("ext_foreign_toplevel_list_v1"))?;
    let source_manager: ExtForeignToplevelImageCaptureSourceManagerV1 =
        connection.bind_singleton(1).map_err(unavailable(
            "ext_foreign_toplevel_image_capture_source_manager_v1",
        ))?;
    let copy_manager: ExtImageCopyCaptureManagerV1 = connection
        .bind_singleton(1)
        .map_err(unavailable("ext_image_copy_capture_manager_v1"))?;
    let shared_memory: WlShm = connection
        .bind_singleton(1)
        .map_err(unavailable("wl_shm"))?;
    let mut captures = ThumbnailCaptures::default();
    connection
        .async_roundtrip()
        .await
        .map_err(WaylandProtocolError::Io)?;
    connection.dispatch_events(&mut captures);

    captures.pending_captures = windows
        .into_iter()
        .filter_map(|window| {
            let listed = captures
                .listed_toplevels
                .iter()
                .find(|listed| listed.window == window)?;
            let source = source_manager.create_source(&mut connection, listed.handle);
            let session = copy_manager.create_session_with_cb(
                &mut connection,
                source,
                ext_image_copy_capture_manager_v1::Options::empty(),
                session_constrained,
            );
            Some(PendingCapture {
                window,
                session,
                stage: CaptureStage::Negotiating {
                    buffer_extent: BufferExtent::Unannounced,
                    shm_formats: Vec::new(),
                },
            })
        })
        .collect();
    dispatch_while(&mut connection, &mut captures, |stage| {
        matches!(stage, CaptureStage::Negotiating { .. })
    })
    .await?;

    captures
        .pending_captures
        .iter_mut()
        .try_for_each(|capture| start_frame_capture(&mut connection, shared_memory, capture))?;
    dispatch_while(&mut connection, &mut captures, |stage| {
        matches!(stage, CaptureStage::Capturing { .. })
    })
    .await?;

    Ok(captures
        .pending_captures
        .into_iter()
        .filter_map(|capture| match capture.stage {
            CaptureStage::Captured(frame_memory) => Some(CapturedFrame {
                window: capture.window,
                frame_memory,
            }),
            CaptureStage::Negotiating { .. }
            | CaptureStage::Negotiated { .. }
            | CaptureStage::Capturing { .. }
            | CaptureStage::Abandoned => None,
        })
        .collect())
}

fn start_frame_capture(
    connection: &mut Connection<ThumbnailCaptures>,
    shared_memory: WlShm,
    capture: &mut PendingCapture,
) -> io::Result<()> {
    let CaptureStage::Negotiated { extent, shm_format } = capture.stage else {
        return Ok(());
    };
    let frame_memory = FrameMemory::allocated(extent, shm_format)?;
    let pool = shared_memory.create_pool(
        connection,
        frame_memory.pool_descriptor()?,
        extent.byte_length().cast_signed(),
    );
    let buffer = pool.create_buffer(
        connection,
        0,
        extent.width.cast_signed(),
        extent.height.cast_signed(),
        extent.stride().cast_signed(),
        shm_format,
    );
    pool.destroy(connection);
    let frame = capture
        .session
        .create_frame_with_cb(connection, frame_copied);
    frame.attach_buffer(connection, buffer);
    frame.damage_buffer(
        connection,
        0,
        0,
        extent.width.cast_signed(),
        extent.height.cast_signed(),
    );
    frame.capture(connection);
    capture.stage = CaptureStage::Capturing {
        frame,
        frame_memory,
    };
    Ok(())
}

async fn dispatch_while(
    connection: &mut Connection<ThumbnailCaptures>,
    captures: &mut ThumbnailCaptures,
    still_waiting: impl Fn(&CaptureStage) -> bool,
) -> Result<(), WaylandProtocolError> {
    while captures
        .pending_captures
        .iter()
        .any(|capture| still_waiting(&capture.stage))
    {
        connection
            .async_flush()
            .await
            .map_err(WaylandProtocolError::Io)?;
        connection
            .async_recv_events()
            .await
            .map_err(WaylandProtocolError::Io)?;
        connection.dispatch_events(captures);
    }
    Ok(())
}
