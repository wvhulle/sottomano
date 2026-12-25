use std::{ffi::CString, io, mem::take};

use futures::{StreamExt, TryStreamExt, stream};
use tokio::{
    io::AsyncReadExt,
    net::unix::pipe::{self, Receiver},
};
use wayrs_client::{Connection, global::GlobalExt, protocol::WlSeat};
use wayrs_protocols::ext_data_control_v1::{ExtDataControlManagerV1, ExtDataControlOfferV1};

use super::{
    WatchedSelection,
    copied_formats::{
        CopiedSelection, PASSWORD_MANAGER_HINT_MIME_TYPE, PASSWORD_MANAGER_SECRET_HINT, ReadFormat,
        previewed_mime_types,
    },
    secret_text::CopiedSecret,
    watch_events::{AnnouncedOffer, DeviceLife, SelectionChange, WatchDispatch, device_event},
};
use crate::system_protocol_clients::wayland_protocol_errors::WaylandProtocolError;

const CONCURRENT_FORMAT_RECEIVES: usize = 16;

pub(super) struct SelectionWatch {
    conn: Connection<WatchDispatch>,
    dispatch: WatchDispatch,
}

pub(super) enum WatchStep {
    Changed(WatchedSelection),
    DeviceFinished,
}

async fn received_content(mut receiver: Receiver) -> io::Result<Vec<u8>> {
    let mut content = Vec::new();
    receiver.read_to_end(&mut content).await?;
    Ok(content)
}

impl SelectionWatch {
    pub(super) async fn connect() -> Result<Self, WaylandProtocolError> {
        let mut conn =
            Connection::<WatchDispatch>::connect().map_err(WaylandProtocolError::Connect)?;
        conn.async_roundtrip()
            .await
            .map_err(WaylandProtocolError::Io)?;
        let Some(seat_global) = conn
            .globals()
            .iter()
            .find(|global| global.is::<WlSeat>())
            .cloned()
        else {
            return Err(WaylandProtocolError::NoSeat);
        };
        let seat: WlSeat = seat_global.bind(&mut conn, 1..=8).map_err(|source| {
            WaylandProtocolError::ProtocolUnavailable {
                protocol: "wl_seat",
                source,
            }
        })?;
        let manager: ExtDataControlManagerV1 = conn.bind_singleton(1..=1).map_err(|source| {
            WaylandProtocolError::ProtocolUnavailable {
                protocol: "ext_data_control_manager_v1",
                source,
            }
        })?;
        manager.get_data_device_with_cb(&mut conn, seat, device_event);
        conn.async_roundtrip()
            .await
            .map_err(WaylandProtocolError::Io)?;
        Ok(Self {
            conn,
            dispatch: WatchDispatch::default(),
        })
    }

    pub(super) async fn next_change(&mut self) -> Result<WatchStep, WaylandProtocolError> {
        loop {
            self.conn.dispatch_events(&mut self.dispatch);
            if self.dispatch.device_life == DeviceLife::Finished {
                return Ok(WatchStep::DeviceFinished);
            }
            if let Some(latest_change) = self.latest_selection_change() {
                return Ok(WatchStep::Changed(self.read_change(latest_change).await?));
            }
            self.conn
                .async_flush()
                .await
                .map_err(WaylandProtocolError::Io)?;
            self.conn
                .async_recv_events()
                .await
                .map_err(WaylandProtocolError::Io)?;
        }
    }

    fn latest_selection_change(&mut self) -> Option<SelectionChange> {
        let mut selection_changes = take(&mut self.dispatch.selection_changes);
        let latest_change = selection_changes.pop();
        selection_changes
            .into_iter()
            .for_each(|superseded| match superseded {
                SelectionChange::Offered(announced) => announced.offer.destroy(&mut self.conn),
                SelectionChange::Cleared => {}
            });
        latest_change
    }

    async fn read_change(
        &mut self,
        change: SelectionChange,
    ) -> Result<WatchedSelection, WaylandProtocolError> {
        let SelectionChange::Offered(AnnouncedOffer { offer, mime_types }) = change else {
            return Ok(WatchedSelection::Empty);
        };
        let hint = mime_types
            .iter()
            .find(|mime_type| mime_type.as_c_str() == PASSWORD_MANAGER_HINT_MIME_TYPE)
            .cloned();
        if let Some(hint_mime_type) = hint {
            let hints = self.receive_formats(offer, vec![hint_mime_type]).await?;
            if hints
                .iter()
                .any(|hint| hint.content == PASSWORD_MANAGER_SECRET_HINT)
            {
                let secret_formats = self
                    .receive_formats(offer, previewed_mime_types(&mime_types))
                    .await?;
                offer.destroy(&mut self.conn);
                return Ok(WatchedSelection::Secret(CopiedSecret::from(
                    secret_formats.as_slice(),
                )));
            }
        }
        let read_formats = self
            .receive_formats(offer, previewed_mime_types(&mime_types))
            .await?;
        offer.destroy(&mut self.conn);
        Ok(WatchedSelection::Copied(CopiedSelection::previewing(
            &read_formats,
            &mime_types,
        )))
    }

    async fn receive_formats(
        &mut self,
        offer: ExtDataControlOfferV1,
        mime_types: Vec<CString>,
    ) -> Result<Vec<ReadFormat>, WaylandProtocolError> {
        let receivers = mime_types
            .iter()
            .map(|mime_type| {
                let (sender, receiver) = pipe::pipe()?;
                offer.receive(
                    &mut self.conn,
                    mime_type.clone(),
                    sender.into_blocking_fd()?,
                );
                Ok(receiver)
            })
            .collect::<io::Result<Vec<_>>>()
            .map_err(WaylandProtocolError::Io)?;
        self.conn
            .async_flush()
            .await
            .map_err(WaylandProtocolError::Io)?;
        let contents: Vec<Vec<u8>> = stream::iter(receivers)
            .map(received_content)
            .buffered(CONCURRENT_FORMAT_RECEIVES)
            .try_collect()
            .await
            .map_err(WaylandProtocolError::Io)?;
        Ok(mime_types
            .into_iter()
            .zip(contents)
            .map(|(mime_type, content)| ReadFormat { mime_type, content })
            .collect())
    }
}
