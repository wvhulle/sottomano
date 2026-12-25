use std::{io, process::ExitStatus, string::FromUtf8Error, sync::Arc};

use sottomano_app_integration::browser::branded_browsers::BrandedBrowser;
use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_system_readings::desktop_windows_apps::desktop_entries::DesktopEntries;
use tokio::{
    process::Command,
    task::{JoinError, spawn_blocking},
};

const DESKTOP_ENTRY_SUFFIX: &str = ".desktop";

#[derive(Debug, Clone, thiserror::Error)]
pub enum DefaultBrowserSearchError {
    #[error("cannot ask xdg-settings for the default browser: {0}")]
    SettingsQuery(Arc<io::Error>),
    #[error("xdg-settings ended with {0}")]
    SettingsQueryUnsuccessful(ExitStatus),
    #[error("the default browser name is not utf-8: {0}")]
    BrowserNameNotUtf8(#[from] FromUtf8Error),
    #[error("reading the desktop entries stopped early: {0}")]
    EntriesTaskStopped(Arc<JoinError>),
    #[error("the default browser {app_id} has no launchable desktop entry")]
    BrowserNotLaunchable { app_id: String },
    #[error("no search argument is known for the default browser {app_id}")]
    SearchArgumentUnknown { app_id: String },
}

enum BrowserSearchSyntax {
    FirefoxSearchFlag,
    ChromiumQueryArgument,
}

fn search_syntax(app_id: &str) -> Option<BrowserSearchSyntax> {
    match app_id {
        "firefox" | "firefox-esr" | "firefox-devedition" | "org.mozilla.firefox" => {
            Some(BrowserSearchSyntax::FirefoxSearchFlag)
        }
        branded_app_id => match BrandedBrowser::recognised_app_id(branded_app_id)? {
            BrandedBrowser::LibreWolf => Some(BrowserSearchSyntax::FirefoxSearchFlag),
            BrandedBrowser::Chromium | BrandedBrowser::GoogleChrome | BrandedBrowser::Brave => {
                Some(BrowserSearchSyntax::ChromiumQueryArgument)
            }
        },
    }
}

pub async fn default_browser_search_launch(
    searched_text: String,
) -> Result<ProgramLaunch, DefaultBrowserSearchError> {
    let queried = Command::new("xdg-settings")
        .args(["get", "default-web-browser"])
        .output()
        .await
        .map_err(|query_failure| {
            DefaultBrowserSearchError::SettingsQuery(Arc::new(query_failure))
        })?;
    if !queried.status.success() {
        return Err(DefaultBrowserSearchError::SettingsQueryUnsuccessful(
            queried.status,
        ));
    }
    let entry_name = String::from_utf8(queried.stdout)?;
    let entry_name = entry_name.trim();
    let app_id = entry_name
        .strip_suffix(DESKTOP_ENTRY_SUFFIX)
        .unwrap_or(entry_name)
        .to_owned();
    let Some(syntax) = search_syntax(&app_id) else {
        return Err(DefaultBrowserSearchError::SearchArgumentUnknown { app_id });
    };
    let entries = spawn_blocking(DesktopEntries::load)
        .await
        .map_err(|join_failure| {
            DefaultBrowserSearchError::EntriesTaskStopped(Arc::new(join_failure))
        })?;
    let Some(browser) = entries.launchable_app(&app_id) else {
        return Err(DefaultBrowserSearchError::BrowserNotLaunchable { app_id });
    };
    let search_arguments = match syntax {
        BrowserSearchSyntax::FirefoxSearchFlag => vec!["--search".to_owned(), searched_text],
        BrowserSearchSyntax::ChromiumQueryArgument => vec![format!("? {searched_text}")],
    };
    Ok(ProgramLaunch {
        arguments: browser
            .launch
            .arguments
            .into_iter()
            .chain(search_arguments)
            .collect(),
        ..browser.launch
    })
}
