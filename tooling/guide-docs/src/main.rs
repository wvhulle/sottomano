use std::{collections::BTreeMap, fs, io, path::Path, process::ExitCode};

use clap::{Parser, ValueEnum};
use sottomano_panel_nodes::group_indicators::node_tree::ListedMenu;

use crate::{
    guide_tables::{GroupTable, MenusTable, menu_page_name},
    marked_sections::{MarkedSectionError, filled_sections},
    shell_menus::{MenuListingError, shell_menus},
};

mod guide_tables;
mod marked_sections;
mod shell_menus;

const GUIDE_DIRECTORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/guide");
const MENUS_PAGE: &str = "README.md";
const MENUS_SECTION: &str = "menus";

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum DocsMode {
    Check,
    Write,
}

#[derive(Debug, Parser)]
#[command(about = "Regenerate the indicator tables in docs/guide from the shell's menus.")]
struct GuideDocsCommandLine {
    #[arg(
        long = "check",
        value_enum,
        num_args = 0,
        default_value = "write",
        default_missing_value = "check",
        help = "Fail when a page is stale instead of rewriting it."
    )]
    docs_mode: DocsMode,
}

#[derive(Debug, thiserror::Error)]
enum GuideDocsFailure {
    #[error("{0}")]
    MenuListing(#[from] MenuListingError),
    #[error("docs/guide/{page}: {source}")]
    Page { page: String, source: io::Error },
    #[error("docs/guide/{page}: {source}")]
    Section {
        page: String,
        source: MarkedSectionError,
    },
}

fn page_sections(menus: &[ListedMenu]) -> BTreeMap<String, BTreeMap<String, String>> {
    menus
        .iter()
        .map(|menu| {
            let group_sections = menu
                .groups
                .iter()
                .map(|group| {
                    (
                        format!("indicators:{}", group.title),
                        GroupTable { group }.to_string(),
                    )
                })
                .collect();
            (menu_page_name(menu), group_sections)
        })
        .chain([(
            MENUS_PAGE.to_owned(),
            BTreeMap::from([(MENUS_SECTION.to_owned(), MenusTable { menus }.to_string())]),
        )])
        .collect()
}

fn stale_pages(guide_directory: &Path) -> Result<BTreeMap<String, String>, GuideDocsFailure> {
    let menus = shell_menus()?;
    page_sections(&menus)
        .into_iter()
        .map(|(page, sections)| {
            let current = match fs::read_to_string(guide_directory.join(&page)) {
                Ok(current) => current,
                Err(source) => return Err(GuideDocsFailure::Page { page, source }),
            };
            match filled_sections(&current, sections) {
                Ok(updated) if updated == current => Ok(None),
                Ok(updated) => Ok(Some((page, updated))),
                Err(source) => Err(GuideDocsFailure::Section { page, source }),
            }
        })
        .filter_map(Result::transpose)
        .collect()
}

fn main() -> Result<ExitCode, GuideDocsFailure> {
    let guide_directory = Path::new(GUIDE_DIRECTORY);
    let stale = stale_pages(guide_directory)?;
    match GuideDocsCommandLine::parse().docs_mode {
        DocsMode::Check if stale.is_empty() => Ok(ExitCode::SUCCESS),
        DocsMode::Check => {
            stale
                .keys()
                .for_each(|page| eprintln!("docs/guide/{page} is stale; run `cargo guide-docs`"));
            Ok(ExitCode::FAILURE)
        }
        DocsMode::Write => {
            stale.into_iter().try_for_each(|(page, updated)| {
                println!("updated docs/guide/{page}");
                fs::write(guide_directory.join(&page), updated)
                    .map_err(|source| GuideDocsFailure::Page { page, source })
            })?;
            Ok(ExitCode::SUCCESS)
        }
    }
}

#[cfg(test)]
mod guide_freshness_tests {
    use std::{collections::BTreeSet, fs, path::Path};

    use super::{GUIDE_DIRECTORY, menu_page_name, shell_menus, stale_pages};

    #[test]
    fn every_page_with_indicator_tables_belongs_to_a_menu() {
        let tabled_pages: BTreeSet<String> = fs::read_dir(GUIDE_DIRECTORY)
            .unwrap()
            .map(Result::unwrap)
            .filter(|page| {
                fs::read_to_string(page.path())
                    .unwrap()
                    .contains("<!-- indicators:")
            })
            .map(|page| page.file_name().into_string().unwrap())
            .collect();
        let menu_pages: BTreeSet<String> =
            shell_menus().unwrap().iter().map(menu_page_name).collect();
        assert_eq!(tabled_pages, menu_pages);
    }

    #[test]
    fn guide_tables_match_the_menus() {
        let stale: Vec<String> = stale_pages(Path::new(GUIDE_DIRECTORY))
            .unwrap()
            .into_keys()
            .collect();
        assert_eq!(stale, Vec::<String>::new(), "run `cargo guide-docs`");
    }
}
