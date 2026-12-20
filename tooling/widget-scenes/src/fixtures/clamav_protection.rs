use std::{path::PathBuf, sync::Arc, time::Duration};

use protection_status_proxy::{
    DaemonState, DatabaseAge, LatestDetection, OnAccessState, ProtectionReductions,
    ProtectionState, ReducedSetting, ScanProgress, SignatureFreshness, UpdaterState,
};
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    services_menu::{
        clamav_protection_group::ClamavProtectionMessage, menu_routing::ServicesMenuMessage,
    },
};
use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::clamav_protection::lazaret_dbus_unresolved_detections::UnresolvedDetections;
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

fn unix_seconds_before(clock: Clock, earlier_by: Duration) -> i64 {
    clock.utc().timestamp() - i64::try_from(earlier_by.as_secs()).expect("fixture spans fit i64")
}

fn unix_seconds_after(clock: Clock, later_by: Duration) -> i64 {
    clock.utc().timestamp() + i64::try_from(later_by.as_secs()).expect("fixture spans fit i64")
}

fn services_message(message: ClamavProtectionMessage) -> PanelMenusMessage {
    PanelMenusMessage::BottomEnd(BottomEndMessage::Services(
        ServicesMenuMessage::ClamavProtection(message),
    ))
}

fn protection_seed(messages: [ClamavProtectionMessage; 5]) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Services,
        position: Position::Top,
        families: vec![IndicatorGroupFamily::ClamavProtection],
        messages: messages.into_iter().map(services_message).collect(),
    }
}

#[must_use]
pub fn detection_messages(clock: Clock) -> [ClamavProtectionMessage; 5] {
    [
        ClamavProtectionMessage::Unresolved(Ok(Arc::new(UnresolvedDetections {
            detection_count: 2,
        }))),
        ClamavProtectionMessage::LatestDetection(Ok(Arc::new(LatestDetection::Detected {
            signature_name: "Win.Test.EICAR_HDB-1".to_owned(),
            file_path: PathBuf::from("/home/demo/Downloads/eicar.com"),
            last_seen_unix_seconds: unix_seconds_before(clock, Duration::from_mins(12)),
        }))),
        ClamavProtectionMessage::Protection(Ok(Arc::new(ProtectionState::Gathered {
            daemon_state: DaemonState::Answering,
            on_access_state: OnAccessState::Monitoring,
            protection_reductions: ProtectionReductions::SettingsReduced {
                reduced_settings: vec![
                    ReducedSetting::Expiring {
                        setting_name: "OnAccessPrevention".to_owned(),
                        expires_at_unix_seconds: unix_seconds_after(clock, Duration::from_mins(45)),
                    },
                    ReducedSetting::Permanent {
                        setting_name: "ScanArchive".to_owned(),
                    },
                ],
            },
        }))),
        ClamavProtectionMessage::Freshness(Ok(Arc::new(SignatureFreshness::Checked {
            database_age: DatabaseAge::Aging {
                built_at_unix_seconds: unix_seconds_before(clock, Duration::from_hours(52)),
            },
            updater_state: UpdaterState::Failing,
        }))),
        ClamavProtectionMessage::Scan(Ok(Arc::new(ScanProgress::ManualScanning {
            inspected_file_count: 18_204,
            planned_file_count: 41_877,
            threat_count: 1,
        }))),
    ]
}

#[must_use]
pub fn clear_messages(clock: Clock) -> [ClamavProtectionMessage; 5] {
    [
        ClamavProtectionMessage::Unresolved(Ok(Arc::new(UnresolvedDetections {
            detection_count: 0,
        }))),
        ClamavProtectionMessage::LatestDetection(Ok(Arc::new(LatestDetection::NoDetection))),
        ClamavProtectionMessage::Protection(Ok(Arc::new(ProtectionState::Gathered {
            daemon_state: DaemonState::Answering,
            on_access_state: OnAccessState::Monitoring,
            protection_reductions: ProtectionReductions::NothingReduced,
        }))),
        ClamavProtectionMessage::Freshness(Ok(Arc::new(SignatureFreshness::Checked {
            database_age: DatabaseAge::Fresh {
                built_at_unix_seconds: unix_seconds_before(clock, Duration::from_hours(3)),
            },
            updater_state: UpdaterState::Healthy,
        }))),
        ClamavProtectionMessage::Scan(Ok(Arc::new(ScanProgress::Idle))),
    ]
}

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    protection_seed(detection_messages(clock))
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}

pub fn clear_group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(protection_seed(clear_messages(clock)), config, clock)
}
