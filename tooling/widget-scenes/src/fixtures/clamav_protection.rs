use std::{
    path::Path,
    time::{Duration, SystemTime},
};

use protection_status_proxy::{
    DaemonState, DatabaseAge, DatabaseBuild, DatabaseReading, DetectedFile, ExpiringReduction,
    FileCount, ManualScan, ManualScanPhase, OnAccessState, OpenDetection, ProtectionReductions,
    ReductionsReading, ScheduledScan, SettingKey, SignatureName, ThreatCount, UpdaterState,
};
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    services_menu::{
        clamav_protection_group::{ClamavProtectionMessage, protection_feeds::ProtectionDelivery},
        menu_routing::ServicesMenuMessage,
    },
};
use sottomano_panel_menus::{
    panel_bars::bottom_bar::BottomBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::BottomEndMenuKey},
};
use sottomano_system_readings::clamav_protection::lazaret_dbus_open_detections::OpenDetections;
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

fn moment_before(clock: Clock, earlier_by: Duration) -> SystemTime {
    SystemTime::from(clock.utc()) - earlier_by
}

fn moment_after(clock: Clock, later_by: Duration) -> SystemTime {
    SystemTime::from(clock.utc()) + later_by
}

fn services_message(delivery: ProtectionDelivery) -> PanelMenusMessage {
    PanelMenusMessage::Bottom(BottomBarMessage::End(BottomEndMessage::Services(
        ServicesMenuMessage::ClamavProtection(ClamavProtectionMessage::Delivered(delivery)),
    )))
}

fn protection_seed(deliveries: Vec<ProtectionDelivery>) -> MenuSeed {
    MenuSeed {
        topic: MenuPath::from(BottomEndMenuKey::Services),
        position: Position::Top,
        families: vec![IndicatorGroupFamily::ClamavProtection],
        messages: deliveries.into_iter().map(services_message).collect(),
    }
}

fn eicar_detection(file_path: &str, last_seen: SystemTime) -> OpenDetection {
    OpenDetection {
        signature: SignatureName::from("Win.Test.EICAR_HDB-1".to_owned()),
        file: DetectedFile::from(Path::new(file_path)),
        last_seen,
    }
}

#[must_use]
pub fn detection_deliveries(clock: Clock) -> Vec<ProtectionDelivery> {
    vec![
        ProtectionDelivery::Detections(Ok(OpenDetections {
            detections: vec![
                eicar_detection(
                    "/home/demo/Downloads/eicar.com",
                    moment_before(clock, Duration::from_mins(12)),
                ),
                eicar_detection(
                    "/home/demo/Downloads/eicar.zip",
                    moment_before(clock, Duration::from_hours(3)),
                ),
            ],
        })),
        ProtectionDelivery::Daemon(Ok(DaemonState::Answering)),
        ProtectionDelivery::OnAccess(Ok(OnAccessState::Monitoring)),
        ProtectionDelivery::Reductions(Ok(ReductionsReading::Read(ProtectionReductions {
            permanent: vec![SettingKey::from("ScanArchive".to_owned())],
            expiring: vec![ExpiringReduction {
                setting: SettingKey::from("OnAccessPrevention".to_owned()),
                restored_at: moment_after(clock, Duration::from_mins(45)),
            }],
        }))),
        ProtectionDelivery::Database(Ok(DatabaseReading::Built(DatabaseBuild {
            built_at: moment_before(clock, Duration::from_hours(52)),
            age: DatabaseAge::Aging,
        }))),
        ProtectionDelivery::Updater(Ok(UpdaterState::Failing)),
        ProtectionDelivery::ManualScan(Ok(ManualScan {
            phase: ManualScanPhase::Scanning,
            inspected_files: FileCount::from(18_204),
            planned_files: FileCount::from(41_877),
            threats: ThreatCount::from(1),
        })),
        ProtectionDelivery::ScheduledScan(Ok(ScheduledScan::Inactive)),
    ]
}

#[must_use]
pub fn clear_deliveries(clock: Clock) -> Vec<ProtectionDelivery> {
    vec![
        ProtectionDelivery::Detections(Ok(OpenDetections {
            detections: Vec::new(),
        })),
        ProtectionDelivery::Daemon(Ok(DaemonState::Answering)),
        ProtectionDelivery::OnAccess(Ok(OnAccessState::Monitoring)),
        ProtectionDelivery::Reductions(Ok(
            ReductionsReading::Read(ProtectionReductions::default()),
        )),
        ProtectionDelivery::Database(Ok(DatabaseReading::Built(DatabaseBuild {
            built_at: moment_before(clock, Duration::from_hours(3)),
            age: DatabaseAge::Fresh,
        }))),
        ProtectionDelivery::Updater(Ok(UpdaterState::Healthy)),
        ProtectionDelivery::ManualScan(Ok(ManualScan {
            phase: ManualScanPhase::Idle,
            inspected_files: FileCount::default(),
            planned_files: FileCount::default(),
            threats: ThreatCount::default(),
        })),
        ProtectionDelivery::ScheduledScan(Ok(ScheduledScan::Inactive)),
    ]
}

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    protection_seed(detection_deliveries(clock))
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}

pub fn clear_group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(protection_seed(clear_deliveries(clock)), config, clock)
}
