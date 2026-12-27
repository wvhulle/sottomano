use sottomano_surfaces::hover_cards::latest_source_value::LatestSourceValue;
use sottomano_system_readings::{
    steam_client_files::{
        steam_app_kinds::SteamLibraryRole,
        steam_app_manifests::InstalledSteamApp,
        steam_library_usage::{
            SteamLibraryFolderUsage, SteamLibraryUsage, SteamLibraryUsageSource,
        },
        steam_log_lines::SteamAppId,
    },
    theme_icons::icon_requests::{IconRequest, window_theme_icon_request},
};
use uom::si::{f64::Ratio, ratio::ratio};

pub(super) fn steam_game_icon_request(app_id: SteamAppId) -> IconRequest {
    window_theme_icon_request(&format!("steam_icon_{}", app_id.number))
}

#[derive(Clone, Copy)]
pub struct LibraryEntry<'library> {
    pub installed_app: &'library InstalledSteamApp,
    pub folder_usage: &'library SteamLibraryFolderUsage,
}

pub(super) fn library_entries(
    library_usage: &SteamLibraryUsage,
) -> impl Iterator<Item = LibraryEntry<'_>> {
    library_usage
        .folders
        .iter()
        .flat_map(|folder_usage| {
            folder_usage
                .library_folder
                .installed_apps
                .iter()
                .map(move |installed_app| LibraryEntry {
                    installed_app,
                    folder_usage,
                })
        })
        .filter(|entry| entry.installed_app.size_on_disk_bytes > 0)
}

pub(super) fn entries_in_role(
    library_usage: &SteamLibraryUsage,
    role: SteamLibraryRole,
) -> impl Iterator<Item = LibraryEntry<'_>> {
    library_entries(library_usage).filter(move |entry| {
        library_usage
            .app_kinds
            .installed_app_kind(entry.installed_app.app_id)
            .library_role()
            == role
    })
}

pub(super) fn library_share(
    installed_app: &InstalledSteamApp,
    library_usage: &SteamLibraryUsage,
) -> Ratio {
    let library_bytes: u64 = library_entries(library_usage)
        .map(|entry| entry.installed_app.size_on_disk_bytes)
        .sum();
    let game_bytes = installed_app.size_on_disk_bytes as f64;
    let total_bytes = library_bytes.max(1) as f64;
    Ratio::new::<ratio>((game_bytes / total_bytes).clamp(0.0, 1.0))
}

pub type SteamLibraryReading = LatestSourceValue<SteamLibraryUsageSource>;

pub(super) fn installed_entry(
    library: &SteamLibraryReading,
    app_id: SteamAppId,
) -> Option<LibraryEntry<'_>> {
    library_entries(library.get()?).find(|entry| entry.installed_app.app_id == app_id)
}
