use std::path::PathBuf;

use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::{background_work::own_bus_snapshot_subscription, clock::Clock},
    hover_cards::hover_card_body::Section,
};
use sottomano_system_readings::{
    SnapshotDelivery, network_connectivity::tailscale_policy_file::TailscalePolicyFile,
    system_protocol_clients::dbus_desktop_buses::OnBus,
};

use crate::{
    group_indicators::subscribed_snapshot::SubscribedSnapshot,
    panel_menus::{
        menu_routing::PanelMenusMessage,
        network_menu::tailnet_group::{
            TailnetMessage, policy_file::tailscale_policy_file_sections,
        },
    },
};

pub(super) enum PolicyFileAccess {
    NoApiToken,
    ApiToken {
        token_path: PathBuf,
        policy_file: Box<SubscribedSnapshot<TailscalePolicyFile>>,
    },
}

impl PolicyFileAccess {
    pub(super) fn receive(
        &mut self,
        delivery: SnapshotDelivery<TailscalePolicyFile>,
        clock: Clock,
    ) {
        if let PolicyFileAccess::ApiToken { policy_file, .. } = self {
            policy_file.receive(delivery, clock);
        }
    }

    pub(super) fn card_sources(&self) -> Subscription<PanelMenusMessage> {
        match self {
            PolicyFileAccess::NoApiToken => Subscription::none(),
            PolicyFileAccess::ApiToken { token_path, .. } => {
                own_bus_snapshot_subscription::<TailscalePolicyFile, _>(
                    token_path.clone(),
                    |buses, inputs| OnBus { buses, inputs },
                )
                .map(TailnetMessage::PolicyFileFetched)
                .map(PanelMenusMessage::from)
            }
        }
    }

    pub(super) fn sections(&self) -> Vec<Section> {
        match self {
            PolicyFileAccess::NoApiToken => Vec::new(),
            PolicyFileAccess::ApiToken { policy_file, .. } => {
                policy_file.sections_described_by(tailscale_policy_file_sections)
            }
        }
    }
}
