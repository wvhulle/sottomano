use std::collections::HashMap;

use iced::{Task, task::Handle};
use sottomano_app_integration::browser::firefox::favicons::RawFavicon;
use sottomano_system_readings::desktop_windows_apps::{
    tab_favicon_fetch::fetch_favicons, workspace_window_snapshot::Snapshot,
};

use crate::icon_catalog::icon_handle::IconHandle;

#[derive(Default)]
pub struct Favicons {
    pub cached: HashMap<String, IconHandle>,
    favicon_urls: Vec<String>,
    fetch: FaviconFetch,
}

#[derive(Default)]
enum FaviconFetch {
    #[default]
    Idle,
    Running {
        _aborts_on_drop: Handle,
    },
}

impl Favicons {
    pub fn merge(&mut self, fetched: HashMap<String, RawFavicon>) {
        self.cached.extend(
            fetched
                .into_iter()
                .filter(|(favicon_url, _)| self.favicon_urls.binary_search(favicon_url).is_ok())
                .map(|(favicon_url, raw_favicon)| (favicon_url, IconHandle::from(raw_favicon))),
        );
        self.fetch = FaviconFetch::Idle;
    }

    pub fn track_shown_favicons(
        &mut self,
        window_snapshot: &Snapshot,
    ) -> Task<HashMap<String, RawFavicon>> {
        let mut favicon_urls: Vec<String> = window_snapshot
            .all_windows()
            .filter_map(|window_entry| window_entry.caption.favicon_key())
            .map(str::to_owned)
            .collect();
        favicon_urls.sort_unstable();
        favicon_urls.dedup();
        if favicon_urls == self.favicon_urls {
            return Task::none();
        }
        self.cached
            .retain(|favicon_url, _| favicon_urls.binary_search(favicon_url).is_ok());
        let unfetched: Vec<String> = favicon_urls
            .iter()
            .filter(|favicon_url| !self.cached.contains_key(*favicon_url))
            .cloned()
            .collect();
        self.favicon_urls = favicon_urls;
        if unfetched.is_empty() {
            return Task::none();
        }
        let (fetch_task, fetch_handle) = Task::future(fetch_favicons(unfetched)).abortable();
        self.fetch = FaviconFetch::Running {
            _aborts_on_drop: fetch_handle.abort_on_drop(),
        };
        fetch_task
    }
}
