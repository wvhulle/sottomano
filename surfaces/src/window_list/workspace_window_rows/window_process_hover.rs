use iced::Task;
use sottomano_app_integration::terminal::WindowProcesses;
use sottomano_system_readings::desktop_windows_apps::{
    nix_package_facts::PackageWatch, process_tree_inspection::Watched,
};
use sottomano_toml_config::Config;

use super::{WindowList, WindowListMessage};
use crate::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::{Caption, Section, SectionBody, SectionContent},
    window_list::{
        process_tree::process_tree_widget,
        window_hover_card::{inspection_section, nix_package_facts_section},
    },
};

#[derive(Debug, Clone, Copy, Default)]
pub(super) enum ProcessHover {
    #[default]
    Idle,
    Watching(u64),
}

impl WindowList {
    pub fn hover_process(
        &mut self,
        watched: Option<Watched>,
        config: &Config,
        clock: Clock,
    ) -> Task<WindowListMessage> {
        let Some(watched) = watched else {
            self.hovered_window = ProcessHover::Idle;
            self.process_tree.stop();
            self.inspection.stop();
            self.package_facts.stop();
            return Task::none();
        };
        self.hovered_window = ProcessHover::Watching(watched.window);
        Task::batch([
            self.process_tree.start_hover_fetch(
                watched.clone(),
                WindowListMessage::ProcessTreeScanned,
                config,
                clock,
            ),
            self.inspection.start_hover_fetch(
                watched.clone(),
                |fetched| WindowListMessage::ProcessInspected(Box::new(fetched)),
                config,
                clock,
            ),
            self.package_facts.start_hover_fetch(
                PackageWatch {
                    watched,
                    upstream_branch: config.output_windows.nixpkgs_branch.clone(),
                    nixos_flake: config.output_windows.nixos_flake.clone(),
                },
                |fetched| WindowListMessage::PackageFactsRead(Box::new(fetched)),
                config,
                clock,
            ),
        ])
    }

    #[must_use]
    pub fn process_sections(&self, window_processes: &WindowProcesses) -> Vec<Section> {
        let ProcessHover::Watching(window) = self.hovered_window else {
            return Vec::new();
        };
        [
            self.inspection.section(inspection_section),
            self.package_facts.section(nix_package_facts_section),
            self.process_tree.section(|tree| {
                let kept = window_processes
                    .window_terminal_pids(window)
                    .map_or_else(|| tree.clone(), |kept| tree.pruned_to(kept));
                SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Drawn(process_tree_widget(&kept, &self.folding)),
                }
            }),
        ]
        .into()
    }
}
