#[cfg(test)]
mod favicon_lookup_tests;
mod profile_database_queries;

use std::{
    collections::HashMap,
    env, fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use diesel::{QueryResult, SqliteConnection};
use futures::Stream;
use sottomano_compositor_model::{
    compositor_window_facts::{WindowAppId, WindowTitle},
    compositor_window_state::CompositorWindowState,
};

use self::profile_database_queries::{
    history_pages_titled, open_read_only, origin_icon, page_icon, root_icon,
};
use crate::{
    blocking_background_work::blocking,
    delivery_cadence_drivers::ChangeWatchFailure,
    desktop_windows_apps::window_title_labels::{
        WindowLabel, firefox_page_titles::strip_unread_badge,
    },
    system_protocol_clients::inotify_directory_changes::{WatchTarget, changes},
};

const PLACES_DB: &str = "places.sqlite";
const FAVICONS_DB: &str = "favicons.sqlite";
const WAL_SUFFIX: &str = "-wal";

#[derive(Debug, Clone)]
pub struct RawFavicon {
    pub bytes: Vec<u8>,
    pub kind: FaviconKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaviconKind {
    Raster,
    Svg,
}

#[must_use]
pub fn firefox_keys(compositor: &CompositorWindowState) -> Vec<String> {
    let mut keys: Vec<String> = compositor
        .windows
        .values()
        .filter_map(|window| {
            let WindowAppId::Reported(app_id) = &window.app_id else {
                return None;
            };
            let WindowTitle::Titled(title) = &window.title else {
                return None;
            };
            WindowLabel::classify(app_id, title)
                .favicon_key()
                .map(str::to_owned)
        })
        .collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}

pub async fn resolve(titles: Vec<String>) -> HashMap<String, RawFavicon> {
    if titles.is_empty() {
        return HashMap::new();
    }
    blocking("favicons", move || {
        fresh_database_copies()
            .and_then(|database_copies| resolve_in_copies(&database_copies, titles))
            .unwrap_or_default()
    })
    .await
}

fn resolve_in_copies(
    database_copies: &ProfileDatabaseCopies,
    titles: Vec<String>,
) -> Option<HashMap<String, RawFavicon>> {
    let mut places = open_read_only(&database_copies.places)?;
    let mut favicons = open_read_only(&database_copies.favicons)?;
    Some(
        titles
            .into_iter()
            .filter_map(|title| {
                let favicon = resolve_one(&mut places, &mut favicons, &title)?;
                Some((title, favicon))
            })
            .collect(),
    )
}

struct ProfileDatabaseCopies {
    places: PathBuf,
    favicons: PathBuf,
}

fn fresh_database_copies() -> Option<ProfileDatabaseCopies> {
    let Some(cache_dir) = state_dir() else {
        tracing::debug!("favicons: no writable state directory");
        return None;
    };
    let Some(profile) = profile_dir() else {
        tracing::debug!("favicons: no Firefox profile under ~/.mozilla/firefox");
        return None;
    };
    let Some(places) = fresh_copy(&profile, &cache_dir, PLACES_DB) else {
        tracing::debug!(
            "favicons: cannot copy {PLACES_DB} from {}",
            profile.display()
        );
        return None;
    };
    let Some(favicons) = fresh_copy(&profile, &cache_dir, FAVICONS_DB) else {
        tracing::debug!(
            "favicons: cannot copy {FAVICONS_DB} from {}",
            profile.display()
        );
        return None;
    };
    Some(ProfileDatabaseCopies { places, favicons })
}

fn resolve_one(
    places: &mut SqliteConnection,
    favicons: &mut SqliteConnection,
    title: &str,
) -> Option<RawFavicon> {
    let urls = candidate_urls(places, title);
    if urls.is_empty() {
        tracing::debug!("favicons: no history title matches {title:?}");
        return None;
    }
    let icon_bytes = urls
        .iter()
        .find_map(|url| usable_icon(url, page_icon(favicons, url)))
        .or_else(|| {
            let origin = urls.first().and_then(|first_url| url_origin(first_url))?;
            usable_icon(origin, origin_icon(favicons, origin))
                .or_else(|| usable_icon(origin, root_icon(favicons, origin)))
        });
    if icon_bytes.is_none() {
        tracing::debug!(
            "favicons: {title:?} matched {} urls but none has an icon",
            urls.len()
        );
    }
    icon_bytes.map(|bytes| RawFavicon {
        kind: classify(&bytes),
        bytes,
    })
}

fn candidate_urls(places: &mut SqliteConnection, title: &str) -> Vec<String> {
    history_pages_titled(places, title)
        .unwrap_or_else(|query_failure| {
            tracing::debug!("favicons: history query failed: {query_failure}");
            Vec::new()
        })
        .into_iter()
        .filter(|page| strip_unread_badge(&page.title) == title)
        .map(|page| page.url)
        .collect()
}

fn usable_icon(address: &str, icon_query: QueryResult<Option<Vec<u8>>>) -> Option<Vec<u8>> {
    icon_query
        .inspect_err(|query_failure| {
            tracing::warn!("favicons: icon query for {address}: {query_failure}");
        })
        .ok()?
        .filter(|icon_bytes| !icon_bytes.is_empty())
}

fn url_origin(url: &str) -> Option<&str> {
    let (scheme, rest) = url.split_once("://")?;
    let host_len = rest.find('/').unwrap_or(rest.len());
    (host_len > 0).then(|| &url[..scheme.len() + 3 + host_len])
}

fn profile_dir() -> Option<PathBuf> {
    let home = env::var_os("HOME")?;
    let firefox_dir = PathBuf::from(home).join(".mozilla/firefox");
    fs::read_dir(&firefox_dir)
        .inspect_err(|listing_failure| {
            tracing::debug!(
                "favicons: cannot list {}: {listing_failure}",
                firefox_dir.display()
            );
        })
        .ok()?
        .filter_map(|profile_entry| {
            profile_entry
                .inspect_err(|entry_failure| {
                    tracing::debug!(
                        "favicons: profile entry in {}: {entry_failure}",
                        firefox_dir.display()
                    );
                })
                .ok()
        })
        .filter_map(|entry| {
            let places = entry.path().join("places.sqlite");
            let modified = fs::metadata(&places)
                .and_then(|metadata| metadata.modified())
                .inspect_err(|metadata_failure| {
                    tracing::debug!(
                        "favicons: no history in {}: {metadata_failure}",
                        places.display()
                    );
                })
                .ok()?;
            Some((modified, entry.path()))
        })
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, path)| path)
}

fn state_dir() -> Option<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))?;
    let dir = base.join("sottomano/favicons");
    fs::create_dir_all(&dir)
        .inspect_err(|create_failure| {
            tracing::warn!(
                "favicons: cannot create {}: {create_failure}",
                dir.display()
            );
        })
        .ok()?;
    Some(dir)
}

pub fn profile_changes() -> impl Stream<Item = Result<(), ChangeWatchFailure>> + Send {
    let written = profile_dir()
        .into_iter()
        .flat_map(|profile| {
            [PLACES_DB, FAVICONS_DB].into_iter().flat_map(move |name| {
                [
                    profile.join(name),
                    profile.join(format!("{name}{WAL_SUFFIX}")),
                ]
            })
        })
        .map(WatchTarget::File)
        .collect();
    changes(written)
}

fn fresh_copy(profile: &Path, cache_dir: &Path, name: &str) -> Option<PathBuf> {
    let database = copy_when_newer(&profile.join(name), &cache_dir.join(name))?;
    let wal_name = format!("{name}{WAL_SUFFIX}");
    if copy_when_newer(&profile.join(&wal_name), &cache_dir.join(&wal_name)).is_none() {
        let stale_wal = cache_dir.join(wal_name);
        if let Err(remove_failure) = fs::remove_file(&stale_wal)
            && remove_failure.kind() != ErrorKind::NotFound
        {
            tracing::warn!(
                "favicons: cannot remove {}: {remove_failure}",
                stale_wal.display()
            );
        }
    }
    Some(database)
}

fn copy_when_newer(src: &Path, dst: &Path) -> Option<PathBuf> {
    let src_time = fs::metadata(src)
        .and_then(|metadata| metadata.modified())
        .inspect_err(|metadata_failure| {
            tracing::debug!("favicons: no {}: {metadata_failure}", src.display());
        })
        .ok()?;
    let stale = match fs::metadata(dst).and_then(|metadata| metadata.modified()) {
        Ok(dst_time) => src_time > dst_time,
        Err(metadata_failure) => {
            if metadata_failure.kind() != ErrorKind::NotFound {
                tracing::debug!("favicons: cached {}: {metadata_failure}", dst.display());
            }
            true
        }
    };
    if stale {
        fs::copy(src, dst)
            .inspect_err(|copy_failure| {
                tracing::warn!(
                    "favicons: cannot copy {} to {}: {copy_failure}",
                    src.display(),
                    dst.display()
                );
            })
            .ok()?;
    }
    Some(dst.to_path_buf())
}

fn classify(blob: &[u8]) -> FaviconKind {
    let body = blob.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(blob);
    match body.trim_ascii_start() {
        [b'<', ..] | [0x1f, 0x8b, ..] => FaviconKind::Svg,
        _ => FaviconKind::Raster,
    }
}
