use std::ffi::CString;

use wayrs_client::{EventCtx, proxy::Proxy};
use wayrs_protocols::ext_data_control_v1::{
    ExtDataControlDeviceV1, ExtDataControlOfferV1, ext_data_control_device_v1,
    ext_data_control_offer_v1,
};

pub(super) struct AnnouncedOffer {
    pub(super) offer: ExtDataControlOfferV1,
    pub(super) mime_types: Vec<CString>,
}

pub(super) enum SelectionChange {
    Offered(AnnouncedOffer),
    Cleared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DeviceLife {
    Serving,
    Finished,
}

pub(super) struct WatchDispatch {
    pub(super) announced_offers: Vec<AnnouncedOffer>,
    pub(super) selection_changes: Vec<SelectionChange>,
    pub(super) device_life: DeviceLife,
}

impl Default for WatchDispatch {
    fn default() -> Self {
        Self {
            announced_offers: Vec::new(),
            selection_changes: Vec::new(),
            device_life: DeviceLife::Serving,
        }
    }
}

pub(super) fn device_event(
    EventCtx {
        conn, state, event, ..
    }: EventCtx<WatchDispatch, ExtDataControlDeviceV1>,
) {
    match event {
        ext_data_control_device_v1::Event::DataOffer(offer) => {
            conn.set_callback_for(offer, offer_event);
            state.announced_offers.push(AnnouncedOffer {
                offer,
                mime_types: Vec::new(),
            });
        }
        ext_data_control_device_v1::Event::Selection(Some(selected)) => {
            let Some(announced_index) = state
                .announced_offers
                .iter()
                .position(|announced| announced.offer.id() == selected)
            else {
                return;
            };
            let announced = state.announced_offers.swap_remove(announced_index);
            state
                .selection_changes
                .push(SelectionChange::Offered(announced));
        }
        ext_data_control_device_v1::Event::Selection(None) => {
            state.selection_changes.push(SelectionChange::Cleared);
        }
        ext_data_control_device_v1::Event::PrimarySelection(Some(selected)) => {
            let Some(announced_index) = state
                .announced_offers
                .iter()
                .position(|announced| announced.offer.id() == selected)
            else {
                return;
            };
            state
                .announced_offers
                .swap_remove(announced_index)
                .offer
                .destroy(conn);
        }
        ext_data_control_device_v1::Event::Finished => {
            state.device_life = DeviceLife::Finished;
        }
        _ => {}
    }
}

fn offer_event(
    EventCtx {
        state,
        proxy,
        event,
        ..
    }: EventCtx<WatchDispatch, ExtDataControlOfferV1>,
) {
    let ext_data_control_offer_v1::Event::Offer(mime_type) = event else {
        return;
    };
    let Some(announced) = state
        .announced_offers
        .iter_mut()
        .find(|announced| announced.offer == proxy)
    else {
        return;
    };
    announced.mime_types.push(mime_type);
}
