use iced::Subscription;
use protection_status_proxy::{
    DaemonState, DatabaseReading, ManualScan, OnAccessState, ReductionsReading, ScheduledScan,
    UpdaterState,
};
use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, NodeValue, Presence};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_keys::protection_indicators::ProtectionIndicatorKey,
};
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
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};

#[derive(Debug, Clone)]
pub enum ProtectionDelivery {
    Detections(Result<OpenDetections, BusReadError>),
    Daemon(Result<DaemonState, BusReadError>),
    OnAccess(Result<OnAccessState, BusReadError>),
    Reductions(Result<ReductionsReading, BusReadError>),
    Database(Result<DatabaseReading, BusReadError>),
    Updater(Result<UpdaterState, BusReadError>),
    ManualScan(Result<ManualScan, BusReadError>),
    ScheduledScan(Result<ScheduledScan, BusReadError>),
}

pub struct ProtectionReadings {
    pub session_bus: BusLink<SessionBus>,
    pub detections: LatestSourceValue<OpenDetectionsSource>,
    pub daemon: LatestSourceValue<DaemonStateSource>,
    pub on_access: LatestSourceValue<OnAccessStateSource>,
    pub reductions: LatestSourceValue<ReductionsReadingSource>,
    pub database: LatestSourceValue<DatabaseReadingSource>,
    pub updater: LatestSourceValue<UpdaterStateSource>,
    pub manual_scan: LatestSourceValue<ManualScanSource>,
    pub scheduled_scan: LatestSourceValue<ScheduledScanSource>,
}

impl Default for ProtectionReadings {
    fn default() -> Self {
        Self {
            session_bus: BusLink::Connecting,
            detections: LatestSourceValue::default(),
            daemon: LatestSourceValue::default(),
            on_access: LatestSourceValue::default(),
            reductions: LatestSourceValue::default(),
            database: LatestSourceValue::default(),
            updater: LatestSourceValue::default(),
            manual_scan: LatestSourceValue::default(),
            scheduled_scan: LatestSourceValue::default(),
        }
    }
}

impl ProtectionReadings {
    #[must_use]
    pub fn presence(&self) -> Presence {
        NodeValue::from(&self.detections).presence(|_detections| Presence::Listed)
    }

    pub(super) fn receive(
        &mut self,
        delivery: ProtectionDelivery,
        clock: Clock,
    ) -> ProtectionIndicatorKey {
        match delivery {
            ProtectionDelivery::Detections(outcome) => {
                self.detections.receive(outcome, clock);
                ProtectionIndicatorKey::UnresolvedDetections
            }
            ProtectionDelivery::Daemon(outcome) => {
                self.daemon.receive(outcome, clock);
                ProtectionIndicatorKey::ProtectionState
            }
            ProtectionDelivery::OnAccess(outcome) => {
                self.on_access.receive(outcome, clock);
                ProtectionIndicatorKey::ProtectionState
            }
            ProtectionDelivery::Reductions(outcome) => {
                self.reductions.receive(outcome, clock);
                ProtectionIndicatorKey::ProtectionState
            }
            ProtectionDelivery::Database(outcome) => {
                self.database.receive(outcome, clock);
                ProtectionIndicatorKey::SignatureFreshness
            }
            ProtectionDelivery::Updater(outcome) => {
                self.updater.receive(outcome, clock);
                ProtectionIndicatorKey::SignatureFreshness
            }
            ProtectionDelivery::ManualScan(outcome) => {
                self.manual_scan.receive(outcome, clock);
                ProtectionIndicatorKey::ScanProgress
            }
            ProtectionDelivery::ScheduledScan(outcome) => {
                self.scheduled_scan.receive(outcome, clock);
                ProtectionIndicatorKey::ScanProgress
            }
        }
    }

    pub(super) fn feed_subscription(
        &self,
        indicator: ProtectionIndicatorKey,
    ) -> Subscription<ProtectionDelivery> {
        match indicator {
            ProtectionIndicatorKey::UnresolvedDetections => self
                .session_bus
                .subscription(|session_bus| {
                    source_subscription(OpenDetectionsSource { session_bus })
                })
                .map(ProtectionDelivery::Detections),
            ProtectionIndicatorKey::ProtectionState => Subscription::batch([
                self.session_bus
                    .subscription(|session_bus| {
                        source_subscription(DaemonStateSource { session_bus })
                    })
                    .map(ProtectionDelivery::Daemon),
                self.session_bus
                    .subscription(|session_bus| {
                        source_subscription(OnAccessStateSource { session_bus })
                    })
                    .map(ProtectionDelivery::OnAccess),
                self.session_bus
                    .subscription(|session_bus| {
                        source_subscription(ReductionsReadingSource { session_bus })
                    })
                    .map(ProtectionDelivery::Reductions),
            ]),
            ProtectionIndicatorKey::SignatureFreshness => Subscription::batch([
                self.session_bus
                    .subscription(|session_bus| {
                        source_subscription(DatabaseReadingSource { session_bus })
                    })
                    .map(ProtectionDelivery::Database),
                self.session_bus
                    .subscription(|session_bus| {
                        source_subscription(UpdaterStateSource { session_bus })
                    })
                    .map(ProtectionDelivery::Updater),
            ]),
            ProtectionIndicatorKey::ScanProgress => Subscription::batch([
                self.session_bus
                    .subscription(|session_bus| {
                        source_subscription(ManualScanSource { session_bus })
                    })
                    .map(ProtectionDelivery::ManualScan),
                self.session_bus
                    .subscription(|session_bus| {
                        source_subscription(ScheduledScanSource { session_bus })
                    })
                    .map(ProtectionDelivery::ScheduledScan),
            ]),
        }
    }
}
