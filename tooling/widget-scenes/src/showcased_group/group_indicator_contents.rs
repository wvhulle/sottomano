use sottomano_menus::{
    group_indicators::{
        indicator_group_content::{GroupNode, IndicatorGroupContent},
        panel_node::BoxedNode,
    },
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::{
        agenda_menu::{
            caldav_group::CaldavGroupNode, location_group::LocationGroupNode,
            session_focus_group::SessionFocusGroupNode, weather_group::WeatherGroupNode,
        },
        display_menu::{dark_mode_group::DarkModeGroupNode, wallpaper_group::WallpaperGroupNode},
        hardware_menu::{
            compute_group::ComputeGroupNode, memory_board_group::MemoryBoardGroupNode,
        },
        media_menu::{audio_group::AudioGroupNode, voice_dictation_group::VoiceDictationGroupNode},
        network_menu::{tailnet_group::TailnetGroupNode, vpn_tunnels_group::VpnTunnelsGroupNode},
    },
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use crate::showcased_group::ShowcasedGroup;

impl ShowcasedGroup {
    pub(super) fn interactive_group_contents<'view>(
        &'view self,
        config: &'view Config,
        node_states: &'view GroupMenuState,
        clock: Clock,
    ) -> Vec<BoxedNode<'view>> {
        let sole_group = match self {
            ShowcasedGroup::Compute(compute) => {
                return vec![Box::new(ComputeGroupNode {
                    compute,
                    config,
                    node_states,
                })];
            }
            ShowcasedGroup::MemoryBoard(memory_board) => {
                return vec![Box::new(MemoryBoardGroupNode {
                    memory_board,
                    config,
                    node_states,
                })];
            }
            ShowcasedGroup::Weather(weather) => {
                return vec![Box::new(WeatherGroupNode {
                    weather,
                    config,
                    node_states,
                })];
            }
            ShowcasedGroup::Location(location_group) => {
                return vec![Box::new(LocationGroupNode {
                    location_group,
                    config,
                    node_states,
                })];
            }
            ShowcasedGroup::ClaudeUsage(group) => group.group_content(clock),
            ShowcasedGroup::Wallpaper(wallpaper) => {
                return vec![Box::new(WallpaperGroupNode {
                    wallpaper,
                    config,
                    node_states,
                })];
            }
            ShowcasedGroup::DarkMode(dark_mode) => {
                return vec![Box::new(DarkModeGroupNode {
                    dark_mode,
                    config,
                    node_states,
                })];
            }
            ShowcasedGroup::Audio(audio) => {
                return vec![Box::new(AudioGroupNode {
                    audio,
                    config,
                    node_states,
                })];
            }
            ShowcasedGroup::VoiceDictation(voice_dictation) => {
                return vec![Box::new(VoiceDictationGroupNode {
                    voice_dictation,
                    config,
                    node_states,
                })];
            }
            ShowcasedGroup::Caldav(caldav) => {
                return vec![Box::new(CaldavGroupNode {
                    caldav,
                    config,
                    node_states,
                })];
            }
            ShowcasedGroup::Tailnet(tailnet) => {
                return vec![Box::new(TailnetGroupNode {
                    tailnet,
                    config,
                    node_states,
                })];
            }
            ShowcasedGroup::VpnTunnels(vpn_tunnels) => {
                return vec![Box::new(VpnTunnelsGroupNode {
                    vpn_tunnels,
                    config,
                    node_states,
                })];
            }
            ShowcasedGroup::LoginSession(group) => group.group_content(),
            ShowcasedGroup::SessionFocus(session_focus) => {
                return vec![Box::new(SessionFocusGroupNode {
                    session_focus,
                    config,
                    node_states,
                })];
            }
            ShowcasedGroup::AppearancePresets(presets) => {
                presets.group.group_content(presets.appearance)
            }
            listed_group => return listed_group.listed_group_contents(config, node_states, clock),
        };
        vec![legacy_group_node(sole_group, config, node_states)]
    }

    fn listed_group_contents<'view>(
        &'view self,
        config: &'view Config,
        node_states: &'view GroupMenuState,
        clock: Clock,
    ) -> Vec<BoxedNode<'view>> {
        let legacy_contents: Vec<IndicatorGroupContent<'view>> = match self {
            ShowcasedGroup::Media(media) => {
                return media
                    .group
                    .group_nodes(config, node_states, &media.desktop_entries);
            }
            ShowcasedGroup::IdleTimeouts(group) => vec![group.idle_chain_group(config, clock)],
            ShowcasedGroup::Gaming(gaming) => {
                return gaming
                    .menu
                    .group_nodes(config, node_states, &gaming.icon_catalog);
            }
            ShowcasedGroup::Gamepad(gamepad) => {
                return gamepad
                    .group
                    .group_nodes(config, node_states, &gamepad.bindings);
            }
            guest_group => {
                return guest_group.guest_group_contents(config, node_states, clock);
            }
        };
        legacy_contents
            .into_iter()
            .map(|content| legacy_group_node(content, config, node_states))
            .collect()
    }

    fn guest_group_contents<'view>(
        &'view self,
        config: &'view Config,
        node_states: &'view GroupMenuState,
        clock: Clock,
    ) -> Vec<BoxedNode<'view>> {
        let locale = config.calendar.locale;
        let guest_group = match self {
            ShowcasedGroup::PodmanEngines(group) => group.group_content(),
            ShowcasedGroup::VirtualMachines(group) => group.group_content(),
            ShowcasedGroup::NspawnContainers(group) => group.group_content(),
            ShowcasedGroup::DockerEngines(group) => group.group_content(),
            ShowcasedGroup::ApptainerContainers(group) => group.group_content(),
            ShowcasedGroup::VmwareMachines(group) => group.group_content(),
            ShowcasedGroup::VirtualBoxMachines(group) => group.group_content(),
            ShowcasedGroup::WaydroidContainer(group) => group.group_content(),
            ShowcasedGroup::FlatpakSandboxes(group) => group.group_content(),
            ShowcasedGroup::LxcContainers(group) => group.group_content(),
            ShowcasedGroup::IncusInstances(group) => group.group_content(),
            ShowcasedGroup::MicrovmGuests(group) => group.group_content(),
            ShowcasedGroup::CgroupMemoryLimits(group) => group.group_content(config),
            ShowcasedGroup::CiRuns(group) => group.group_content(clock, locale),
            _ => return Vec::new(),
        };
        vec![legacy_group_node(guest_group, config, node_states)]
    }
}

pub(super) fn legacy_group_node<'view>(
    content: IndicatorGroupContent<'view>,
    config: &'view Config,
    node_states: &'view GroupMenuState,
) -> BoxedNode<'view> {
    Box::new(GroupNode::new(content, config, node_states))
}
