use std::collections::HashMap;

use futures::Stream;
use sottomano_app_integration::browser::firefox::favicons::{
    RawFavicon, profile_database_files, resolve_favicons,
};

use crate::{
    blocking_background_work::blocking,
    delivery_cadence_drivers::ChangeWatchFailure,
    system_protocol_clients::inotify_directory_changes::{WatchTarget, changes},
};

pub async fn resolve(titles: Vec<String>) -> HashMap<String, RawFavicon> {
    blocking("favicons", move || resolve_favicons(titles)).await
}

pub fn profile_changes() -> impl Stream<Item = Result<(), ChangeWatchFailure>> + Send {
    changes(
        profile_database_files()
            .into_iter()
            .map(WatchTarget::File)
            .collect(),
    )
}
