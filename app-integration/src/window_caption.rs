use sottomano_bus_contract::browser_window_marker::MarkedTitle;
use sottomano_compositor_model::compositor_window_facts::{WindowAppId, WindowTitle};

use crate::{
    browser::firefox::{
        firefox_tabs::{FirefoxTab, PageSite},
        firefox_title_brands,
    },
    program_icons::theme_icon_name,
    recognised_apps::{RecognisedApp, RecognisedAppKind},
    shell_integration::shell_label::{TerminalShellLabel, WorkingLocation},
    split_app_title::{SplitAppTitle, title_without_brand},
};

const SSH_COMMAND: &str = "ssh";

#[derive(Debug, Clone)]
pub enum IconCandidate {
    Theme(String),
    AppId(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowGroupKey<'label> {
    WorkingDirectory(&'label str),
    RemoteHost(&'label str),
    WebSite {
        host: &'label str,
        app_id: &'label str,
    },
    EditorProject(&'label str),
    MailAccount(&'label str),
    Application(&'label str),
}

impl<'label> WindowGroupKey<'label> {
    #[must_use]
    pub fn heading_text(self) -> &'label str {
        match self {
            WindowGroupKey::WorkingDirectory(text)
            | WindowGroupKey::RemoteHost(text)
            | WindowGroupKey::WebSite { host: text, .. }
            | WindowGroupKey::EditorProject(text)
            | WindowGroupKey::MailAccount(text)
            | WindowGroupKey::Application(text) => text,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupIconPlacement {
    OnHeading,
    OnEachWindow,
}

impl From<WindowGroupKey<'_>> for GroupIconPlacement {
    fn from(group_key: WindowGroupKey<'_>) -> Self {
        match group_key {
            WindowGroupKey::WorkingDirectory(_) | WindowGroupKey::RemoteHost(_) => {
                GroupIconPlacement::OnEachWindow
            }
            WindowGroupKey::WebSite { .. }
            | WindowGroupKey::EditorProject(_)
            | WindowGroupKey::MailAccount(_)
            | WindowGroupKey::Application(_) => GroupIconPlacement::OnHeading,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowCaption {
    TerminalShell(TerminalShellLabel),
    FirefoxTab { app_id: String, tab: FirefoxTab },
    BrowserTab { app_id: String, page: SplitAppTitle },
    EditorFile(SplitAppTitle),
    MailFolder(SplitAppTitle),
    Titled(String),
    Untitled,
}

impl From<TerminalShellLabel> for WindowCaption {
    fn from(terminal_label: TerminalShellLabel) -> Self {
        WindowCaption::TerminalShell(terminal_label)
    }
}

impl WindowCaption {
    #[must_use]
    pub fn titled_window(app_id: &WindowAppId, title: &WindowTitle) -> Self {
        match (app_id, title) {
            (WindowAppId::Reported(app_id), WindowTitle::Titled(title)) => {
                WindowCaption::classify(app_id, title)
            }
            (WindowAppId::Reported(app_id), WindowTitle::Untitled) => {
                WindowCaption::classify(app_id, app_id)
            }
            (WindowAppId::Unreported, WindowTitle::Titled(title)) => {
                WindowCaption::Titled(title.clone())
            }
            (WindowAppId::Unreported, WindowTitle::Untitled) => WindowCaption::Untitled,
        }
    }

    fn classify(app_id: &str, title: &str) -> Self {
        let titled = || WindowCaption::Titled(title.to_owned());
        if let Some(title_brands) = firefox_title_brands(app_id) {
            let unmarked_title = MarkedTitle::from(title).title();
            return WindowCaption::Titled(
                title_without_brand(unmarked_title, title_brands)
                    .unwrap_or(unmarked_title)
                    .to_owned(),
            );
        }
        let Ok(app) = RecognisedApp::try_from(app_id) else {
            return titled();
        };
        let Some(split_title) = app.split_title(title) else {
            return titled();
        };
        match app.kind() {
            RecognisedAppKind::Browser => WindowCaption::BrowserTab {
                app_id: app_id.to_owned(),
                page: split_title,
            },
            RecognisedAppKind::Editor => WindowCaption::EditorFile(split_title),
            RecognisedAppKind::Mail => WindowCaption::MailFolder(split_title),
        }
    }

    #[must_use]
    pub fn icon_candidates(&self, app_id: &WindowAppId) -> Vec<IconCandidate> {
        self.theme_icon()
            .map(IconCandidate::Theme)
            .into_iter()
            .chain(match app_id {
                WindowAppId::Reported(app_id) => Some(IconCandidate::AppId(app_id.clone())),
                WindowAppId::Unreported => None,
            })
            .collect()
    }

    #[must_use]
    pub fn window_group_key<'window>(
        &'window self,
        app_id: &'window WindowAppId,
    ) -> Option<WindowGroupKey<'window>> {
        self.group_key().or(match app_id {
            WindowAppId::Reported(app_id) => Some(WindowGroupKey::Application(app_id)),
            WindowAppId::Unreported => None,
        })
    }

    #[must_use]
    pub fn theme_icon(&self) -> Option<String> {
        theme_icon_name(self.program_name()?).map(ToOwned::to_owned)
    }

    #[must_use]
    pub fn program_name(&self) -> Option<&str> {
        let WindowCaption::TerminalShell(label) = self else {
            return None;
        };
        match &label.working_location {
            WorkingLocation::RemoteHost(_) => Some(SSH_COMMAND),
            WorkingLocation::LocalDirectory(_) => label.foreground_activity.program_name(),
        }
    }

    #[must_use]
    pub fn favicon_key(&self) -> Option<&str> {
        let WindowCaption::FirefoxTab { tab, .. } = self else {
            return None;
        };
        tab.favicon_url()
    }

    #[must_use]
    pub fn group_key(&self) -> Option<WindowGroupKey<'_>> {
        match self {
            WindowCaption::TerminalShell(label) => Some(match &label.working_location {
                WorkingLocation::LocalDirectory(directory) => {
                    WindowGroupKey::WorkingDirectory(directory)
                }
                WorkingLocation::RemoteHost(host) => WindowGroupKey::RemoteHost(host),
            }),
            WindowCaption::FirefoxTab { app_id, tab } => match &tab.site {
                PageSite::Hosted(host) => Some(WindowGroupKey::WebSite { host, app_id }),
                PageSite::Hostless => None,
            },
            WindowCaption::BrowserTab { app_id, page } => page
                .context()
                .map(|host| WindowGroupKey::WebSite { host, app_id }),
            WindowCaption::EditorFile(file) => file.context().map(WindowGroupKey::EditorProject),
            WindowCaption::MailFolder(folder) => folder.context().map(WindowGroupKey::MailAccount),
            WindowCaption::Titled(_) | WindowCaption::Untitled => None,
        }
    }

    #[must_use]
    pub fn subject_text(&self) -> &str {
        match self {
            WindowCaption::TerminalShell(label) => label.foreground_activity.display_text(),
            WindowCaption::FirefoxTab { tab, .. } => &tab.title,
            WindowCaption::BrowserTab { page, .. }
            | WindowCaption::EditorFile(page)
            | WindowCaption::MailFolder(page) => page.subject(),
            WindowCaption::Titled(title) => title,
            WindowCaption::Untitled => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell_integration::shell_label::ForegroundActivity;

    fn firefox_tab_on(app_id: &str, host: &str) -> WindowCaption {
        WindowCaption::FirefoxTab {
            app_id: app_id.to_owned(),
            tab: serde_json::from_value(serde_json::json!({
                "tab_id": 1,
                "window_id": 1,
                "window_title": "Issues",
                "host": host,
                "url": format!("https://{host}/"),
                "favicon_url": "",
                "sound": "silent",
                "container_name": "",
                "privacy": "regular",
                "captures": {"camera": false, "microphone": false, "screen": false},
                "load": "loaded",
                "downloads": {"active": 0, "received": 0, "total": 0},
                "attention": "calm",
                "residence": "loaded",
                "screen_share": "off",
                "zoom_percent": 100,
                "reader_mode": "unavailable",
            }))
            .unwrap(),
        }
    }

    #[test]
    fn firefox_editions_on_one_site_get_separate_group_keys() {
        let release = firefox_tab_on("firefox", "github.com");
        let developer_edition = firefox_tab_on("firefox-devedition", "github.com");
        assert_ne!(release.group_key(), developer_edition.group_key());
        assert_eq!(
            release.group_key().map(WindowGroupKey::heading_text),
            developer_edition
                .group_key()
                .map(WindowGroupKey::heading_text)
        );
    }

    #[test]
    fn unreported_firefox_windows_have_no_site_group() {
        assert_eq!(
            WindowCaption::classify("firefox-devedition", "Issues — Firefox Developer Edition"),
            WindowCaption::Titled("Issues".to_owned())
        );
        assert_eq!(
            WindowCaption::classify("firefox", "Issues — Firefox Developer Edition"),
            WindowCaption::Titled("Issues — Firefox Developer Edition".to_owned())
        );
    }

    fn shell_running(command_line: &str) -> TerminalShellLabel {
        TerminalShellLabel {
            working_location: WorkingLocation::LocalDirectory("sottomano".to_owned()),
            foreground_activity: ForegroundActivity::ShellCommand {
                command_line: command_line.to_owned(),
            },
        }
    }

    fn shell_idle_in(directory: &str) -> WindowCaption {
        WindowCaption::TerminalShell(TerminalShellLabel {
            working_location: WorkingLocation::LocalDirectory(directory.to_owned()),
            foreground_activity: ForegroundActivity::ShellPrompt {
                shell_name: "nu".to_owned(),
            },
        })
    }

    #[test]
    fn running_and_idle_shells_in_one_directory_share_a_group_key() {
        let running = WindowCaption::TerminalShell(shell_running("cargo"));
        let idle = shell_idle_in("sottomano");
        assert_eq!(running.group_key(), idle.group_key());
        assert_ne!(running.group_key(), shell_idle_in("nix").group_key());
        assert_eq!(idle.subject_text(), "nu");
    }
}
