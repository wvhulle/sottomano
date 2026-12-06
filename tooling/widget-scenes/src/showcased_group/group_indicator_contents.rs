use sottomano_menus::{
    group_indicators::panel_node::{ErasedGroup, ErasedNode},
    panel_menus::settings_menu::appearance_presets_group::AppearancePresetsPanel,
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use crate::showcased_group::ShowcasedGroup;

impl ShowcasedGroup {
    pub(super) fn interactive_group_nodes<'view>(
        &'view self,
        config: &'view Config,
        clock: Clock,
    ) -> Vec<ErasedNode<'view>> {
        let sole_group: ErasedNode<'view> = match self {
            ShowcasedGroup::Compute(compute) => ErasedGroup(&**compute).into(),
            ShowcasedGroup::MemoryBoard(memory_board) => ErasedGroup(&**memory_board).into(),
            ShowcasedGroup::Weather(weather) => ErasedGroup(&**weather).into(),
            ShowcasedGroup::Location(location_group) => ErasedGroup(&**location_group).into(),
            ShowcasedGroup::ClaudeUsage(claude_usage) => ErasedGroup(&**claude_usage).into(),
            ShowcasedGroup::Wallpaper(wallpaper) => ErasedGroup(&**wallpaper).into(),
            ShowcasedGroup::DarkMode(dark_mode) => ErasedGroup(&**dark_mode).into(),
            ShowcasedGroup::Audio(audio) => ErasedGroup(&**audio).into(),
            ShowcasedGroup::VoiceDictation(voice_dictation) => {
                ErasedGroup(&**voice_dictation).into()
            }
            ShowcasedGroup::Caldav(caldav) => ErasedGroup(&**caldav).into(),
            ShowcasedGroup::Tailnet(tailnet) => ErasedGroup(&**tailnet).into(),
            ShowcasedGroup::VpnTunnels(vpn_tunnels) => ErasedGroup(&**vpn_tunnels).into(),
            ShowcasedGroup::LoginSession(login_session) => ErasedGroup(&**login_session).into(),
            ShowcasedGroup::SessionFocus(session_focus) => ErasedGroup(&**session_focus).into(),
            ShowcasedGroup::AppearancePresets(presets) => ErasedGroup(AppearancePresetsPanel {
                current: presets.appearance,
            })
            .into(),
            ShowcasedGroup::IdleTimeouts(idle_pause) => ErasedGroup(&**idle_pause).into(),
            ShowcasedGroup::Media(media) => {
                return media.group.group_nodes(&media.desktop_entries, clock);
            }
            ShowcasedGroup::Gaming(gaming) => {
                return gaming.menu.group_nodes(config, &gaming.icon_catalog);
            }
            ShowcasedGroup::Gamepad(gamepad) => {
                return gamepad.group.group_nodes(&gamepad.bindings);
            }
            guest_group => return guest_group.guest_group_nodes(),
        };
        vec![sole_group]
    }

    fn guest_group_nodes(&self) -> Vec<ErasedNode<'_>> {
        let guest_group: ErasedNode<'_> = match self {
            ShowcasedGroup::PodmanEngines(podman_engines) => ErasedGroup(&**podman_engines).into(),
            ShowcasedGroup::VirtualMachines(virtual_machines) => {
                ErasedGroup(&**virtual_machines).into()
            }
            ShowcasedGroup::NspawnContainers(nspawn_containers) => {
                ErasedGroup(&**nspawn_containers).into()
            }
            ShowcasedGroup::DockerEngines(docker_engines) => ErasedGroup(&**docker_engines).into(),
            ShowcasedGroup::ApptainerContainers(family_group) => {
                ErasedGroup(&**family_group).into()
            }
            ShowcasedGroup::VmwareMachines(family_group) => ErasedGroup(&**family_group).into(),
            ShowcasedGroup::VirtualBoxMachines(family_group) => ErasedGroup(&**family_group).into(),
            ShowcasedGroup::WaydroidContainer(waydroid_container) => {
                ErasedGroup(&**waydroid_container).into()
            }
            ShowcasedGroup::FlatpakSandboxes(family_group) => ErasedGroup(&**family_group).into(),
            ShowcasedGroup::LxcContainers(family_group) => ErasedGroup(&**family_group).into(),
            ShowcasedGroup::IncusInstances(incus_instances) => {
                ErasedGroup(&**incus_instances).into()
            }
            ShowcasedGroup::MicrovmGuests(microvm_guests) => ErasedGroup(&**microvm_guests).into(),
            ShowcasedGroup::CgroupMemoryLimits(cgroup_memory_limits) => {
                ErasedGroup(&**cgroup_memory_limits).into()
            }
            ShowcasedGroup::CiRuns(ci_runs) => ErasedGroup(&**ci_runs).into(),
            _ => return Vec::new(),
        };
        vec![guest_group]
    }
}
