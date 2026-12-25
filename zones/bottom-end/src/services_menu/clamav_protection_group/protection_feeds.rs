use iced::Subscription;
use protection_status_proxy::{
    DaemonState, DatabaseReading, ManualScan, OnAccessState, ReductionsReading, ScheduledScan,
    UpdaterState,
};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{CardedNode, IndicatorState, Liveness, NodeAction},
};
use sottomano_surfaces::background_runtime::{background_work::source_subscription, clock::Clock};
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
use sottomano_toml_config::Config;

use super::{
    ClamavProtectionGroup, ClamavProtectionMessage, protection_state::protection_look,
    signature_freshness::freshness_look, unresolved_detections::detections_look,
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

impl ClamavProtectionGroup {
    pub(super) fn receive_delivery(
        &mut self,
        delivery: ProtectionDelivery,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClamavProtectionMessage> {
        match delivery {
            ProtectionDelivery::Detections(outcome) => {
                self.detections.receive(outcome, clock);
                self.raised_unresolved_detections(config, clock)
            }
            ProtectionDelivery::Daemon(outcome) => {
                self.daemon.receive(outcome, clock);
                self.raised_protection_state(config, clock)
            }
            ProtectionDelivery::OnAccess(outcome) => {
                self.on_access.receive(outcome, clock);
                self.raised_protection_state(config, clock)
            }
            ProtectionDelivery::Reductions(outcome) => {
                self.reductions.receive(outcome, clock);
                self.raised_protection_state(config, clock)
            }
            ProtectionDelivery::Database(outcome) => {
                self.database.receive(outcome, clock);
                self.raised_signature_freshness(config, clock)
            }
            ProtectionDelivery::Updater(outcome) => {
                self.updater.receive(outcome, clock);
                self.raised_signature_freshness(config, clock)
            }
            ProtectionDelivery::ManualScan(outcome) => {
                self.manual_scan.receive(outcome, clock);
                NodeAction::None
            }
            ProtectionDelivery::ScheduledScan(outcome) => {
                self.scheduled_scan.receive(outcome, clock);
                NodeAction::None
            }
        }
    }

    fn raised_unresolved_detections(
        &mut self,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClamavProtectionMessage> {
        if self.detections.get().is_none() {
            return NodeAction::None;
        }
        let look = detections_look(&self.detections);
        self.unresolved_detections
            .state
            .raised(
                &NodeAlert::from(look),
                &self.unresolved_detections.name(),
                config,
                clock,
                &self.state,
            )
            .map(ClamavProtectionMessage::UnresolvedDetections)
    }

    fn raised_protection_state(
        &mut self,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClamavProtectionMessage> {
        if self.daemon.get().is_none() {
            return NodeAction::None;
        }
        let look = protection_look(self.protection_readings());
        self.protection_state
            .state
            .raised(
                &NodeAlert::from(look),
                &self.protection_state.name(),
                config,
                clock,
                &self.state,
            )
            .map(ClamavProtectionMessage::ProtectionState)
    }

    fn raised_signature_freshness(
        &mut self,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClamavProtectionMessage> {
        if self.database.get().is_none() {
            return NodeAction::None;
        }
        let look = freshness_look(self.freshness_readings());
        self.signature_freshness
            .state
            .raised(
                &NodeAlert::from(look),
                &self.signature_freshness.name(),
                config,
                clock,
                &self.state,
            )
            .map(ClamavProtectionMessage::SignatureFreshness)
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
            ])
        } else {
            Subscription::none()
        };
        let freshness_feeds = if self.readers_live(&self.signature_freshness.state) {
            Subscription::batch([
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
            ])
        } else {
            Subscription::none()
        };
        let scan_feeds = if self.readers_live(&self.scan_progress.state) {
            Subscription::batch([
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
            ])
        } else {
            Subscription::none()
        };
        Subscription::batch([
            self.session_bus
                .subscription(|session_bus| {
                    source_subscription(OpenDetectionsSource { session_bus })
                })
                .map(ProtectionDelivery::Detections),
            protection_feeds,
            freshness_feeds,
            scan_feeds,
        ])
    }
}
