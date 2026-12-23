use iced::Task;
use sottomano_app_integration::{terminal::WindowProcesses, window_caption::WindowCaption};
use sottomano_compositor_model::compositor_ids::WindowId;
use sottomano_panel_proxy::browser_page_reports::BROWSER_HOST_BINARY;
use sottomano_system_readings::desktop_windows_apps::{
    nix_package_facts::NixPackageFactsSource,
    process_tree_inspection::{InspectionSource, ProcessSource, Watched},
    workspace_window_snapshot::WinEntry,
};
use sottomano_toml_config::Config;

use super::{WindowList, WindowListMessage};
use crate::{
    hover_cards::hover_card_body::{Caption, Section, SectionBadge, SectionBody, SectionContent},
    window_list::{
        process_tree::process_tree_widget,
        window_hover_card::{browser_page_section, inspection_section, nix_package_facts_section},
    },
};

#[must_use]
pub fn browser_page_sections(window_entry: &WinEntry) -> Vec<Section> {
    let WindowCaption::FirefoxTab {
        tab: firefox_tab, ..
    } = &window_entry.caption
    else {
        return Vec::new();
    };
    vec![Section::sourced(
        "Browser page",
        SectionBadge::Push,
        browser_page_section(firefox_tab),
    )]
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) enum ProcessHover {
    #[default]
    Idle,
    Watching(WindowId),
}

impl WindowList {
    pub fn stop_hovering_process(&mut self) {
        self.hovered_window = ProcessHover::Idle;
        self.process_tree.stop();
        self.inspection.stop();
        self.package_facts.stop();
    }

    pub fn hover_process(&mut self, watched: Watched, config: &Config) -> Task<WindowListMessage> {
        self.hovered_window = ProcessHover::Watching(watched.window);
        Task::batch([
            self.process_tree.start_hover_poll(
                ProcessSource {
                    watched: watched.clone(),
                },
                WindowListMessage::ProcessTreeScanned,
                config,
            ),
            self.inspection.start_hover_read_once(
                InspectionSource {
                    watched: watched.clone(),
                },
                |received| WindowListMessage::ProcessInspected(Box::new(received)),
                config,
            ),
            self.package_facts.start_hover_poll(
                NixPackageFactsSource {
                    watched,
                    upstream_branch: config.output_windows.nixpkgs_branch.clone(),
                    nixos_flake: config.output_windows.nixos_flake.clone(),
                },
                |received| WindowListMessage::PackageFactsRead(Box::new(received)),
                config,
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
                    .map_or_else(|| tree.clone(), |kept| tree.pruned_to(kept))
                    .without_named(BROWSER_HOST_BINARY);
                SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Drawn(process_tree_widget(&kept, &self.folding)),
                }
            }),
        ]
        .into()
    }
}
