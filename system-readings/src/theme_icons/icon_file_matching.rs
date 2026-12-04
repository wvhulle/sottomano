use std::path::PathBuf;

use crate::theme_icons::theme_directory_index::{
    DirectorySizing, IndexedTheme, SizedIconDirectory, ThemeDirectoryIndex,
};

pub const SYMBOLIC_ICON_SUFFIX: &str = "-symbolic";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NameVariants {
    SymbolicFirst,
    AsNamed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconFileMatch {
    Found(PathBuf),
    Missing,
}

#[must_use]
pub fn candidate_icon_names(icon_name: &str, name_variants: NameVariants) -> Vec<String> {
    match name_variants {
        NameVariants::SymbolicFirst if !icon_name.ends_with(SYMBOLIC_ICON_SUFFIX) => vec![
            format!("{icon_name}{SYMBOLIC_ICON_SUFFIX}"),
            icon_name.to_owned(),
        ],
        NameVariants::SymbolicFirst | NameVariants::AsNamed => vec![icon_name.to_owned()],
    }
}

#[must_use]
pub fn matching_icon_file(
    theme_index: &ThemeDirectoryIndex,
    icon_name: &str,
    wanted_side_px: u16,
) -> IconFileMatch {
    theme_index
        .searched_themes
        .iter()
        .find_map(|indexed_theme| best_file_in_theme(indexed_theme, icon_name, wanted_side_px))
        .or_else(|| theme_index.unthemed_pixmaps.get(icon_name).cloned())
        .map_or(IconFileMatch::Missing, IconFileMatch::Found)
}

fn best_file_in_theme(
    indexed_theme: &IndexedTheme,
    icon_name: &str,
    wanted_side_px: u16,
) -> Option<PathBuf> {
    indexed_theme
        .sized_directories
        .iter()
        .filter_map(|sized_directory| {
            sized_directory
                .icon_files
                .get(icon_name)
                .map(|path| SizedCandidate {
                    path,
                    size_distance_px: size_distance_px(sized_directory, wanted_side_px),
                })
        })
        .min_by_key(|candidate| candidate.size_distance_px)
        .map(|candidate| candidate.path.clone())
}

struct SizedCandidate<'index> {
    path: &'index PathBuf,
    size_distance_px: u32,
}

fn size_distance_px(sized_directory: &SizedIconDirectory, wanted_side_px: u16) -> u32 {
    let wanted_px = i32::from(wanted_side_px);
    let distance_outside = |lowest_px: i32, highest_px: i32| {
        if wanted_px < lowest_px {
            lowest_px - wanted_px
        } else if wanted_px > highest_px {
            wanted_px - highest_px
        } else {
            0
        }
    };
    let distance_px = match sized_directory.sizing {
        DirectorySizing::Fixed { side_px } => i32::from(side_px) - wanted_px,
        DirectorySizing::Scalable { min_px, max_px } => {
            distance_outside(i32::from(min_px), i32::from(max_px))
        }
        DirectorySizing::Threshold {
            side_px,
            threshold_px,
        } => distance_outside(
            i32::from(side_px) - i32::from(threshold_px),
            i32::from(side_px) + i32::from(threshold_px),
        ),
    };
    distance_px.unsigned_abs()
}
