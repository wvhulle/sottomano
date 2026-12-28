use std::time::Duration;

use sottomano_pipewire_session::{
    GlobalId, ObjectSerial,
    fixture_changes::{FixtureCapture, FixtureCaptureSource, running_capture},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::TopEndMenuKey},
};
use sottomano_system_ids::ProcessId;
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::{
    fixtures::audio::{MICROPHONE_NODE, microphone_device, session_message},
    showcased_group::{MenuSeed, ShowcasedGroup},
};

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    let call_started = clock.wall - Duration::from_mins(14);
    let share_started = clock.wall - Duration::from_mins(3);
    MenuSeed {
        topic: MenuPath::from(TopEndMenuKey::Media),
        position: Position::Top,
        families: vec![IndicatorGroupFamily::Capture],
        messages: microphone_device()
            .into_iter()
            .chain(running_capture(&FixtureCapture {
                process: ProcessId::known(4120),
                application: "Firefox",
                stream_node: GlobalId::known(210),
                stream_serial: ObjectSerial::known(210),
                link: GlobalId::known(211),
                source: FixtureCaptureSource::Microphone {
                    source_node: MICROPHONE_NODE,
                },
                since: call_started,
            }))
            .chain(running_capture(&FixtureCapture {
                process: ProcessId::known(4120),
                application: "Firefox",
                stream_node: GlobalId::known(220),
                stream_serial: ObjectSerial::known(220),
                link: GlobalId::known(221),
                source: FixtureCaptureSource::Screen {
                    producer_node: GlobalId::known(230),
                    producer_description: "niri screencast",
                },
                since: share_started,
            }))
            .chain(running_capture(&FixtureCapture {
                process: ProcessId::known(5310),
                application: "OBS Studio",
                stream_node: GlobalId::known(240),
                stream_serial: ObjectSerial::known(240),
                link: GlobalId::known(241),
                source: FixtureCaptureSource::Microphone {
                    source_node: MICROPHONE_NODE,
                },
                since: share_started,
            }))
            .map(session_message)
            .collect(),
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}
