use std::sync::Arc;

use iced::Subscription;
use protection_status_proxy::{
    DaemonState, DatabaseReading, ManualScan, OnAccessState, ReductionsReading, ScheduledScan,
    UpdaterState,
};
use sottomano_panel_nodes::group_indicators::node_tree::{IndicatorState, Liveness};
use sottomano_surfaces::background_runtime::background_work::pushed_subscription;
use sottomano_system_readings::{
    clamav_protection::{
        lazaret_dbus_daemon_state::DaemonStateSource,
        lazaret_dbus_manual_scan::ManualScanSource,
        lazaret_dbus_on_access_state::OnAccessStateSource,
        lazaret_dbus_open_detections::{OpenDetections, OpenDetectionsSource},
        lazaret_dbus_protection_reductions::ReductionsReadingSource,
        lazaret_dbus_scheduled_scan::ScheduledScanSource,
        lazaret_dbus_signature_database::DatabaseReadingSource,
        lazaret_dbus_updater_state::UpdaterStateSource,
    },
    system_protocol_clients::dbus_desktop_buses::BusReadError,
};

use super::ClamavProtectionGroup;

#[derive(Debug, Clone)]
pub enum ProtectionDelivery {
    Detections(Result<Arc<OpenDetections>, BusReadError>),
    Daemon(Result<Arc<DaemonState>, BusReadError>),
    OnAccess(Result<Arc<OnAccessState>, BusReadError>),
    Reductions(Result<Arc<ReductionsReading>, BusReadError>),
    Database(Result<Arc<DatabaseReading>, BusReadError>),
    Updater(Result<Arc<UpdaterState>, BusReadError>),
    ManualScan(Result<Arc<ManualScan>, BusReadError>),
    ScheduledScan(Result<Arc<ScheduledScan>, BusReadError>),
}

impl ClamavProtectionGroup {
    pub(super) fn receive_delivery(&mut self, delivery: ProtectionDelivery) {
        match delivery {
            ProtectionDelivery::Detections(outcome) => self.detections.receive_pushed(outcome),
            ProtectionDelivery::Daemon(outcome) => self.daemon.receive_pushed(outcome),
            ProtectionDelivery::OnAccess(outcome) => self.on_access.receive_pushed(outcome),
            ProtectionDelivery::Reductions(outcome) => self.reductions.receive_pushed(outcome),
            ProtectionDelivery::Database(outcome) => self.database.receive_pushed(outcome),
            ProtectionDelivery::Updater(outcome) => self.updater.receive_pushed(outcome),
            ProtectionDelivery::ManualScan(outcome) => self.manual_scan.receive_pushed(outcome),
            ProtectionDelivery::ScheduledScan(outcome) => {
                self.scheduled_scan.receive_pushed(outcome);
            }
        }
    }

    fn readers_live(&self, row_state: &IndicatorState) -> bool {
        [self.state.liveness(), row_state.liveness(&self.state)]
            .iter()
            .any(|liveness| *liveness != Liveness::Closed)
    }

    pub(super) fn protection_feeds(&self) -> Subscription<ProtectionDelivery> {
        let protection_feeds = if self.readers_live(&self.protection_state.state) {
            Subscription::batch([
                self.session_bus
                    .subscription(|session_bus| {
                        pushed_subscription(DaemonStateSource { session_bus })
                    })
                    .map(ProtectionDelivery::Daemon),
                self.session_bus
                    .subscription(|session_bus| {
                        pushed_subscription(OnAccessStateSource { session_bus })
                    })
                    .map(ProtectionDelivery::OnAccess),
                self.session_bus
                    .subscription(|session_bus| {
                        pushed_subscription(ReductionsReadingSource { session_bus })
                    })
                    .map(ProtectionDelivery::Reductions),
            ])
        } else {
            Subscription::none()
        };
        let freshness_feeds = if self.readers_live(&self.signature_freshness.state) {
            Subscription::batch([
                self.session_bus
                    .subscription(|session_bus| {
                        pushed_subscription(DatabaseReadingSource { session_bus })
                    })
                    .map(ProtectionDelivery::Database),
                self.session_bus
                    .subscription(|session_bus| {
                        pushed_subscription(UpdaterStateSource { session_bus })
                    })
                    .map(ProtectionDelivery::Updater),
            ])
        } else {
            Subscription::none()
        };
        let scan_feeds = if self.readers_live(&self.scan_progress.state) {
            Subscription::batch([
                self.session_bus
                    .subscription(|session_bus| {
                        pushed_subscription(ManualScanSource { session_bus })
                    })
                    .map(ProtectionDelivery::ManualScan),
                self.session_bus
                    .subscription(|session_bus| {
                        pushed_subscription(ScheduledScanSource { session_bus })
                    })
                    .map(ProtectionDelivery::ScheduledScan),
            ])
        } else {
            Subscription::none()
        };
        Subscription::batch([
            self.session_bus
                .subscription(|session_bus| {
                    pushed_subscription(OpenDetectionsSource { session_bus })
                })
                .map(ProtectionDelivery::Detections),
            protection_feeds,
            freshness_feeds,
            scan_feeds,
        ])
    }
}
