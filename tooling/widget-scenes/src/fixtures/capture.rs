use std::time::Duration;

use sottomano_ctl::system_ids::ProcessId;
use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_pipewire_session::fixture_changes::{
    FixtureCapture, FixtureCaptureSource, running_capture,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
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
        topic: GroupMenuTopic::Media,
        position: Position::Top,
        families: vec![IndicatorGroupFamily::Capture],
        messages: microphone_device()
            .into_iter()
            .chain(running_capture(&FixtureCapture {
                process: ProcessId::try_from(4120).unwrap(),
                application: "Firefox",
                stream_node_id: 210,
                link_id: 211,
                source: FixtureCaptureSource::Microphone {
                    source_node_id: MICROPHONE_NODE,
                },
                since: call_started,
            }))
            .chain(running_capture(&FixtureCapture {
                process: ProcessId::try_from(4120).unwrap(),
                application: "Firefox",
                stream_node_id: 220,
                link_id: 221,
                source: FixtureCaptureSource::Screen {
                    producer_node_id: 230,
                    producer_description: "niri screencast",
                },
                since: share_started,
            }))
            .chain(running_capture(&FixtureCapture {
                process: ProcessId::try_from(5310).unwrap(),
                application: "OBS Studio",
                stream_node_id: 240,
                link_id: 241,
                source: FixtureCaptureSource::Microphone {
                    source_node_id: MICROPHONE_NODE,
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
