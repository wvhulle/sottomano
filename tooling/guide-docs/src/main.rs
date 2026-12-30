use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use clap::Parser;
use sottomano_panel_nodes::group_indicators::node_tree::ListedMenu;

use crate::{
    guide_tables::{GroupTable, MenusTable, menu_page_name},
    heading_icons::{menu_heading_icons, with_heading_icons},
    icon_files::{ICON_DIRECTORY, used_icon_files},
    shell_menus::{MenuListingError, shell_menus},
    sidebar_icons::sidebar_stylesheet,
    table_placeholders::{TablePlaceholderError, with_filled_tables},
};

mod guide_tables;
mod heading_icons;
mod icon_files;
mod shell_menus;
mod sidebar_icons;
mod table_placeholders;

const MENUS_PAGE: &str = "README.md";
const MENUS_TABLE: &str = "menus";
const SIDEBAR_STYLESHEET: &str = "menu-icons.css";

#[derive(Debug, Parser)]
#[command(
    about = "Write the guide pages with the tables and icons of the shell's menus filled in."
)]
struct GuideDocsCommandLine {
    #[arg(
        long,
        default_value = "docs/guide",
        help = "Directory of the hand-written guide pages."
    )]
    guide_sources: PathBuf,
    #[arg(
        long,
        default_value = "target/guide",
        help = "Where to write the filled pages, the icons and the sidebar stylesheet."
    )]
    output: PathBuf,
}

#[derive(Debug, thiserror::Error)]
enum GuideDocsFailure {
    #[error("{0}")]
    MenuListing(#[from] MenuListingError),
    #[error("{}: {source}", path.display())]
    File { path: PathBuf, source: io::Error },
    #[error("{page}: {source}")]
    Placeholder {
        page: String,
        source: TablePlaceholderError,
    },
}

struct PageAdditions {
    tables: BTreeMap<String, String>,
    heading_icons: BTreeMap<String, String>,
}

fn page_additions(menus: &[ListedMenu]) -> BTreeMap<String, PageAdditions> {
    menus
        .iter()
        .map(|menu| {
            let tables = menu
                .groups
                .iter()
                .map(|group| {
                    (
                        format!("indicators:{}", group.title),
                        GroupTable { group }.to_string(),
                    )
                })
                .collect();
            (
                menu_page_name(menu),
                PageAdditions {
                    tables,
                    heading_icons: menu_heading_icons(menu),
                },
            )
        })
        .chain([(
            MENUS_PAGE.to_owned(),
            PageAdditions {
                tables: BTreeMap::from([(
                    MENUS_TABLE.to_owned(),
                    MenusTable { menus }.to_string(),
                )]),
                heading_icons: BTreeMap::new(),
            },
        )])
        .collect()
}

fn filled_page(
    guide_sources: &Path,
    page: &str,
    additions: &PageAdditions,
) -> Result<String, GuideDocsFailure> {
    let page_path = guide_sources.join(page);
    let markdown = fs::read_to_string(&page_path).map_err(|source| GuideDocsFailure::File {
        path: page_path,
        source,
    })?;
    with_filled_tables(
        &with_heading_icons(&markdown, &additions.heading_icons),
        &additions.tables,
    )
    .map_err(|source| GuideDocsFailure::Placeholder {
        page: page.to_owned(),
        source,
    })
}

fn generated_files(guide_sources: &Path) -> Result<BTreeMap<String, Vec<u8>>, GuideDocsFailure> {
    let menus = shell_menus()?;
    let mut generated = used_icon_files(&menus);
    generated.insert(
        SIDEBAR_STYLESHEET.to_owned(),
        sidebar_stylesheet(&menus).into_bytes(),
    );
    for (page, additions) in page_additions(&menus) {
        let markdown = filled_page(guide_sources, &page, &additions)?;
        generated.insert(page, markdown.into_bytes());
    }
    Ok(generated)
}

fn main() -> Result<(), GuideDocsFailure> {
    let command_line = GuideDocsCommandLine::parse();
    let generated = generated_files(&command_line.guide_sources)?;
    let icon_directory = command_line.output.join(ICON_DIRECTORY);
    fs::create_dir_all(&icon_directory).map_err(|source| GuideDocsFailure::File {
        path: icon_directory,
        source,
    })?;
    generated.into_iter().try_for_each(|(file_name, contents)| {
        let path = command_line.output.join(file_name);
        fs::write(&path, contents).map_err(|source| GuideDocsFailure::File { path, source })
    })
}

#[cfg(test)]
mod guide_placeholder_tests {
    use std::{collections::BTreeSet, fs, path::Path};

    use super::{
        MENUS_PAGE, generated_files, menu_page_name, shell_menus,
        table_placeholders::placeholder_name,
    };

    const GUIDE_SOURCES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/guide");

    #[test]
    fn every_page_with_placeholders_is_filled() {
        let placeholder_pages: BTreeSet<String> = fs::read_dir(GUIDE_SOURCES)
            .unwrap()
            .map(Result::unwrap)
            .filter(|page| {
                fs::read_to_string(page.path())
                    .unwrap()
                    .lines()
                    .any(|line| placeholder_name(line).is_some())
            })
            .map(|page| page.file_name().into_string().unwrap())
            .collect();
        let filled_pages: BTreeSet<String> = shell_menus()
            .unwrap()
            .iter()
            .map(menu_page_name)
            .chain([MENUS_PAGE.to_owned()])
            .collect();
        assert_eq!(placeholder_pages, filled_pages);
    }

    #[test]
    fn every_group_has_a_placeholder() {
        generated_files(Path::new(GUIDE_SOURCES)).unwrap();
    }
}
