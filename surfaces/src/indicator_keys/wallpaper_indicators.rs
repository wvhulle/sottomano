use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WallpaperIndicatorKey {
    Lookup,
    Place,
    Article,
    Photo,
}

impl Display for WallpaperIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            WallpaperIndicatorKey::Lookup => "Wallpaper lookup",
            WallpaperIndicatorKey::Place => "Wallpaper place",
            WallpaperIndicatorKey::Article => "Wallpaper article",
            WallpaperIndicatorKey::Photo => "Wallpaper photo",
        })
    }
}
