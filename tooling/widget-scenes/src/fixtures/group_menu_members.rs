use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use crate::{
    fixtures::{
        audio, caldav, capture, ci_runner_tasks, claude_usage, compute, dark_mode, docker_engines,
        idle_lock, incus_instances, location, login_session, media, memory_board,
        nspawn_containers, podman_engines, tailnet, virtual_machines, voice_dictation, vpn_tunnels,
        weather,
    },
    showcase_message::ShowcaseMessage,
    showcased_group::{MenuSeed, ShowcasedGroup},
};

pub fn media_group_menu(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(
        MenuSeed::merged([
            media::seed(clock),
            audio::seed(clock),
            capture::seed(clock),
            voice_dictation::seed(clock),
        ]),
        config,
        clock,
    )
}

pub fn hardware_group_menu(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(
        MenuSeed::merged([compute::seed(clock), memory_board::seed(clock)]),
        config,
        clock,
    )
}

pub fn hardware_menu_runaway_memory_live(clock: Clock) -> Vec<ShowcaseMessage> {
    compute::live(clock)
        .into_iter()
        .chain(memory_board::runaway_growth_live(clock))
        .collect()
}

pub fn hardware_menu_live(clock: Clock) -> Vec<ShowcaseMessage> {
    compute::live(clock)
        .into_iter()
        .chain(memory_board::live(clock))
        .collect()
}

pub fn network_group_menu(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(
        MenuSeed::merged([tailnet::seed(clock), vpn_tunnels::seed(clock)]),
        config,
        clock,
    )
}

pub fn virtualization_group_menu(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(
        MenuSeed::merged([
            virtual_machines::seed(clock),
            incus_instances::seed(clock),
            nspawn_containers::seed(clock),
            podman_engines::seed(clock),
            docker_engines::seed(clock),
        ]),
        config,
        clock,
    )
}

pub fn agenda_group_menu(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(
        MenuSeed::merged([
            caldav::seed(clock),
            weather::seed(clock),
            location::seed(clock),
        ]),
        config,
        clock,
    )
}

pub fn display_group_menu(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(MenuSeed::merged([dark_mode::seed(clock)]), config, clock)
}

pub fn services_group_menu(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(
        MenuSeed::merged([ci_runner_tasks::seed(clock), claude_usage::seed(clock)]),
        config,
        clock,
    )
}

pub fn session_group_menu(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(
        MenuSeed::merged([idle_lock::seed(clock), login_session::seed(clock)]),
        config,
        clock,
    )
}
