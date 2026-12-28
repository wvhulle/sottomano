use sottomano_panel_menus::{
    panel_bars::top_bar::TopBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_pipewire_session::{
    GlobalId, GraphChange, ObjectSerial, OutputKind,
    fixture_changes::{FixtureChannel, FixtureDevice, default_device, measured_peaks},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::TopEndMenuKey},
};
use sottomano_toml_config::{Config, screen_edges::Position};
use sottomano_top_end_zone::{
    TopEndMessage,
    media_menu::{audio_session::AudioSessionMessage, menu_routing::MediaMenuMessage},
};

use crate::{
    fixtures::{cycled, sample},
    showcase_message::ShowcaseMessage,
    showcased_group::{MenuSeed, ShowcasedGroup},
};

const OUTPUT_PEAKS: &[f32] = &[0.55, 0.72, 0.4, 0.63, 0.5];
const INPUT_PEAKS: &[f32] = &[0.2, 0.05, 0.3, 0.1];
pub(crate) const MICROPHONE_NODE: GlobalId = GlobalId::known(58);

pub(crate) fn session_message(graph_change: GraphChange) -> PanelMenusMessage {
    PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Media(
        MediaMenuMessage::AudioSession(AudioSessionMessage::Changed(graph_change)),
    )))
}

pub(crate) fn microphone_device() -> Vec<GraphChange> {
    default_device(&FixtureDevice {
        channel: FixtureChannel::Microphone,
        node: MICROPHONE_NODE,
        serial: ObjectSerial::known(58),
        description: "Blue Yeti",
        percent: 38,
        output_kind: OutputKind::Speaker,
    })
}

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: MenuPath::from(TopEndMenuKey::Media),
        position: Position::Top,
        families: vec![IndicatorGroupFamily::Audio],
        messages: default_device(&FixtureDevice {
            channel: FixtureChannel::Speaker,
            node: GlobalId::known(56),
            serial: ObjectSerial::known(56),
            description: "Built-in Audio Analog Stereo",
            percent: 64,
            output_kind: OutputKind::Headphones,
        })
        .into_iter()
        .chain(microphone_device())
        .chain(peaks(0))
        .map(session_message)
        .collect(),
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}

pub fn live(clock: Clock) -> Vec<ShowcaseMessage> {
    let tick = sample(clock);
    peaks(tick)
        .into_iter()
        .map(|graph_change| ShowcaseMessage::PanelMenus(session_message(graph_change)))
        .collect()
}

fn peaks(tick: u32) -> Vec<GraphChange> {
    measured_peaks(cycled(OUTPUT_PEAKS, tick), cycled(INPUT_PEAKS, tick))
}
