use std::ops::ControlFlow;

use sottomano_menus::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::{
        agenda_menu::menu_routing::AgendaMenuInteraction,
        display_menu::menu_routing::DisplayMenuInteraction,
        gaming_menu::menu_routing::GamingMenuInteraction,
        hardware_menu::menu_routing::HardwareMenuInteraction,
        media_menu::menu_routing::MediaMenuInteraction, menu_routing::PanelMenusInteraction,
        network_menu::menu_routing::NetworkMenuInteraction,
        services_menu::menu_routing::ServicesMenuInteraction,
        session_menu::menu_routing::SessionMenuInteraction,
        settings_menu::appearance_presets_group::AppearancePresetsMessage,
        virtualization_menu::menu_routing::VirtualizationMenuInteraction,
    },
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use crate::showcased_group::ShowcasedGroup;

impl ShowcasedGroup {
    pub fn interact(
        &mut self,
        group_interaction: IndicatorGroupInteraction,
        config: &Config,
        clock: Clock,
    ) -> Result<(), Box<IndicatorGroupInteraction>> {
        match (self, group_interaction) {
            (
                ShowcasedGroup::AppLauncher(launcher),
                IndicatorGroupInteraction::AppLauncher(launcher_message),
            ) => {
                let _ = launcher.group.update(launcher_message, config);
            }
            (
                ShowcasedGroup::Compute(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Hardware(
                    HardwareMenuInteraction::Compute(interaction),
                )),
            ) => {
                let _ = group.interact(interaction, config, clock);
            }
            (
                ShowcasedGroup::MemoryBoard(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Hardware(
                    HardwareMenuInteraction::MemoryBoard(interaction),
                )),
            ) => {
                let _ = group.interact(interaction, config, clock);
            }
            (
                ShowcasedGroup::Weather(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Agenda(
                    AgendaMenuInteraction::Weather(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::Location(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Agenda(
                    AgendaMenuInteraction::Location(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::IdleTimeouts(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Session(
                    SessionMenuInteraction::IdlePause(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::Wallpaper(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Display(
                    DisplayMenuInteraction::Wallpaper(expansion),
                )),
            ) => {
                let _ = group.interact(expansion);
            }
            (
                ShowcasedGroup::Caldav(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Agenda(
                    AgendaMenuInteraction::Caldav(expansion),
                )),
            ) => {
                let _ = group.interact(expansion);
            }
            (
                ShowcasedGroup::BottomPanel(session) | ShowcasedGroup::WorkspaceSidebar(session),
                IndicatorGroupInteraction::OutputWindows(interaction),
            ) => {
                let _ = session.output_windows.interact(interaction);
            }
            (
                ShowcasedGroup::AppearancePresets(presets),
                IndicatorGroupInteraction::AppearancePresets(presets_message),
            ) => match presets_message {
                AppearancePresetsMessage::Apply(preset) => {
                    presets.appearance = preset.applied_to(presets.appearance);
                }
                AppearancePresetsMessage::Expansion(expansion) => {
                    presets.group.update_expansion(expansion);
                }
            },
            (ShowcasedGroup::MenuMembers(groups), unclaimed) => {
                return groups
                    .iter_mut()
                    .try_fold(unclaimed, |unclaimed, member| {
                        match member.interact(unclaimed, config, clock) {
                            Ok(()) => ControlFlow::Break(()),
                            Err(still_unclaimed) => ControlFlow::Continue(*still_unclaimed),
                        }
                    })
                    .continue_value()
                    .map_or(Ok(()), |unclaimed| Err(Box::new(unclaimed)));
            }
            (other_group, unclaimed) => {
                return other_group.interact_session_groups(unclaimed, config, clock);
            }
        }
        Ok(())
    }

    fn interact_session_groups(
        &mut self,
        group_interaction: IndicatorGroupInteraction,
        config: &Config,
        clock: Clock,
    ) -> Result<(), Box<IndicatorGroupInteraction>> {
        match (self, group_interaction) {
            (
                ShowcasedGroup::LoginSession(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Session(
                    SessionMenuInteraction::LoginSession(interaction),
                )),
            ) => {
                let _ = group.interact(interaction, config, clock);
            }
            (
                ShowcasedGroup::SessionFocus(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Agenda(
                    AgendaMenuInteraction::SessionFocus(message),
                )),
            ) => {
                let _ = group.update(message, &config.panel_menus.agenda.session_focus, clock);
            }
            (
                ShowcasedGroup::WindowMenuBar(menu_bar),
                IndicatorGroupInteraction::WindowMenuBar(interaction),
            ) => {
                let _ = menu_bar.group.interact(interaction);
            }
            (
                ShowcasedGroup::DarkMode(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Display(
                    DisplayMenuInteraction::DarkMode(interaction),
                )),
            ) => {
                let _ = group.interact(interaction, clock);
            }
            (
                ShowcasedGroup::Gaming(gaming),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Gaming(
                    GamingMenuInteraction::SteamDownloads(interaction),
                )),
            ) => {
                let _ = gaming.menu.steam_downloads_group.interact(interaction);
            }
            (
                ShowcasedGroup::Gaming(gaming),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Gaming(
                    GamingMenuInteraction::SteamGames(interaction),
                )),
            ) => {
                let _ = gaming
                    .menu
                    .steam_games_group
                    .interact(interaction, config, clock);
            }
            (service_group, unclaimed) => {
                return service_group.interact_service_groups(unclaimed, config, clock);
            }
        }
        Ok(())
    }

    fn interact_service_groups(
        &mut self,
        group_interaction: IndicatorGroupInteraction,
        config: &Config,
        clock: Clock,
    ) -> Result<(), Box<IndicatorGroupInteraction>> {
        match (self, group_interaction) {
            (
                ShowcasedGroup::ClaudeUsage(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Services(
                    ServicesMenuInteraction::ClaudeUsage(interaction),
                )),
            ) => {
                let _ = group.interact(interaction, config);
            }
            (
                ShowcasedGroup::Media(media),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Media(
                    MediaMenuInteraction::Media(interaction),
                )),
            ) => {
                let _ = media.group.interact(interaction, clock);
            }
            (
                ShowcasedGroup::Audio(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Media(
                    MediaMenuInteraction::Audio(message),
                )),
            ) => {
                let _ = group.update(message, clock);
            }
            (
                ShowcasedGroup::Gamepad(gamepad),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Gaming(
                    GamingMenuInteraction::Gamepad(interaction),
                )),
            ) => {
                let _ = gamepad.group.interact(interaction);
            }
            (
                ShowcasedGroup::VoiceDictation(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Media(
                    MediaMenuInteraction::VoiceDictation(interaction),
                )),
            ) => {
                let _ = group.interact(interaction, config, clock);
            }
            (
                ShowcasedGroup::VpnTunnels(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Network(
                    NetworkMenuInteraction::VpnTunnels(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::Tailnet(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Network(
                    NetworkMenuInteraction::Tailnet(interaction),
                )),
            ) => {
                let _ = group.interact(interaction, config, clock);
            }
            (
                ShowcasedGroup::CiRuns(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Services(
                    ServicesMenuInteraction::CiRuns(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::IncusInstances(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Virtualization(
                    VirtualizationMenuInteraction::IncusInstances(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::MicrovmGuests(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Virtualization(
                    VirtualizationMenuInteraction::MicrovmGuests(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::CgroupMemoryLimits(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Virtualization(
                    VirtualizationMenuInteraction::CgroupMemoryLimits(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (guest_group, unclaimed) => return guest_group.interact_guest_group(unclaimed),
        }
        Ok(())
    }

    fn interact_guest_group(
        &mut self,
        group_interaction: IndicatorGroupInteraction,
    ) -> Result<(), Box<IndicatorGroupInteraction>> {
        match (self, group_interaction) {
            (
                ShowcasedGroup::PodmanEngines(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Virtualization(
                    VirtualizationMenuInteraction::PodmanEngines(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::VirtualMachines(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Virtualization(
                    VirtualizationMenuInteraction::VirtualMachines(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::NspawnContainers(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Virtualization(
                    VirtualizationMenuInteraction::NspawnContainers(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::DockerEngines(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Virtualization(
                    VirtualizationMenuInteraction::DockerEngines(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::ApptainerContainers(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Virtualization(
                    VirtualizationMenuInteraction::ApptainerContainers(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::VmwareMachines(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Virtualization(
                    VirtualizationMenuInteraction::VmwareMachines(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::VirtualBoxMachines(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Virtualization(
                    VirtualizationMenuInteraction::VirtualBoxMachines(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::WaydroidContainer(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Virtualization(
                    VirtualizationMenuInteraction::WaydroidContainer(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::FlatpakSandboxes(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Virtualization(
                    VirtualizationMenuInteraction::FlatpakSandboxes(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (
                ShowcasedGroup::LxcContainers(group),
                IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Virtualization(
                    VirtualizationMenuInteraction::LxcContainers(interaction),
                )),
            ) => {
                let _ = group.interact(interaction);
            }
            (_, unclaimed) => return Err(Box::new(unclaimed)),
        }
        Ok(())
    }
}
