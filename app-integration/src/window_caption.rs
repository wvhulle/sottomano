use sottomano_compositor_model::compositor_window_facts::{WindowAppId, WindowTitle};

use crate::{
    browser::firefox::{
        FIREFOX_APP_IDS, firefox_page_title,
        page_reports::{PageSite, ReportedBrowserPage},
    },
    program_icons::theme_icon_name,
    recognised_apps::{RecognisedApp, RecognisedAppKind},
    split_app_title::SplitAppTitle,
    terminal::shell_label::{TerminalShellLabel, WorkingLocation},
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
    WebSite(&'label str),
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
            | WindowGroupKey::WebSite(text)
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
            WindowGroupKey::WebSite(_)
            | WindowGroupKey::EditorProject(_)
            | WindowGroupKey::MailAccount(_)
            | WindowGroupKey::Application(_) => GroupIconPlacement::OnHeading,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowCaption {
    Labelled(WindowLabel),
    Unlabelled,
}

impl From<TerminalShellLabel> for WindowCaption {
    fn from(terminal_label: TerminalShellLabel) -> Self {
        WindowCaption::Labelled(WindowLabel::TerminalShell(terminal_label))
    }
}

impl From<ReportedBrowserPage> for WindowCaption {
    fn from(reported_page: ReportedBrowserPage) -> Self {
        WindowCaption::Labelled(WindowLabel::FirefoxTab(reported_page))
    }
}

impl WindowCaption {
    #[must_use]
    pub fn titled_window(app_id: &WindowAppId, title: &WindowTitle) -> Self {
        match (app_id, title) {
            (WindowAppId::Reported(app_id), WindowTitle::Titled(title)) => {
                WindowCaption::Labelled(WindowLabel::classify(app_id, title))
            }
            (WindowAppId::Reported(app_id), WindowTitle::Untitled) => {
                WindowCaption::Labelled(WindowLabel::classify(app_id, app_id))
            }
            (WindowAppId::Unreported, WindowTitle::Titled(title)) => {
                WindowCaption::Labelled(WindowLabel::Titled(title.clone()))
            }
            (WindowAppId::Unreported, WindowTitle::Untitled) => WindowCaption::Unlabelled,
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
        match self {
            WindowCaption::Labelled(label) => label.theme_icon(),
            WindowCaption::Unlabelled => None,
        }
    }

    #[must_use]
    pub fn program_name(&self) -> Option<&str> {
        match self {
            WindowCaption::Labelled(label) => label.program_name(),
            WindowCaption::Unlabelled => None,
        }
    }

    #[must_use]
    pub fn favicon_key(&self) -> Option<&str> {
        match self {
            WindowCaption::Labelled(label) => label.favicon_key(),
            WindowCaption::Unlabelled => None,
        }
    }

    #[must_use]
    pub fn group_key(&self) -> Option<WindowGroupKey<'_>> {
        match self {
            WindowCaption::Labelled(label) => label.group_key(),
            WindowCaption::Unlabelled => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowLabel {
    TerminalShell(TerminalShellLabel),
    FirefoxTab(ReportedBrowserPage),
    BrowserTab(SplitAppTitle),
    EditorFile(SplitAppTitle),
    MailFolder(SplitAppTitle),
    Titled(String),
}

impl WindowLabel {
    #[must_use]
    pub fn classify(app_id: &str, title: &str) -> Self {
        let titled = || WindowLabel::Titled(title.to_owned());
        if FIREFOX_APP_IDS.contains(&app_id) {
            return WindowLabel::Titled(firefox_page_title(title).to_owned());
        }
        let Ok(app) = RecognisedApp::try_from(app_id) else {
            return titled();
        };
        let Some(split_title) = app.split_title(title) else {
            return titled();
        };
        match app.kind() {
            RecognisedAppKind::Browser => WindowLabel::BrowserTab(split_title),
            RecognisedAppKind::Editor => WindowLabel::EditorFile(split_title),
            RecognisedAppKind::Mail => WindowLabel::MailFolder(split_title),
        }
    }

    #[must_use]
    pub fn theme_icon(&self) -> Option<String> {
        theme_icon_name(self.program_name()?).map(ToOwned::to_owned)
    }

    #[must_use]
    pub fn program_name(&self) -> Option<&str> {
        let WindowLabel::TerminalShell(label) = self else {
            return None;
        };
        match &label.working_location {
            WorkingLocation::RemoteHost(_) => Some(SSH_COMMAND),
            WorkingLocation::LocalDirectory(_) => label.foreground_activity.program_name(),
        }
    }

    #[must_use]
    pub fn favicon_key(&self) -> Option<&str> {
        let WindowLabel::FirefoxTab(reported_page) = self else {
            return None;
        };
        reported_page.favicon_url()
    }

    #[must_use]
    pub fn group_key(&self) -> Option<WindowGroupKey<'_>> {
        match self {
            WindowLabel::TerminalShell(label) => Some(match &label.working_location {
                WorkingLocation::LocalDirectory(directory) => {
                    WindowGroupKey::WorkingDirectory(directory)
                }
                WorkingLocation::RemoteHost(host) => WindowGroupKey::RemoteHost(host),
            }),
            WindowLabel::FirefoxTab(reported_page) => match &reported_page.site {
                PageSite::Hosted(host) => Some(WindowGroupKey::WebSite(host)),
                PageSite::Hostless => None,
            },
            WindowLabel::BrowserTab(page) => page.context().map(WindowGroupKey::WebSite),
            WindowLabel::EditorFile(file) => file.context().map(WindowGroupKey::EditorProject),
            WindowLabel::MailFolder(folder) => folder.context().map(WindowGroupKey::MailAccount),
            WindowLabel::Titled(_) => None,
        }
    }

    #[must_use]
    pub fn subject_text(&self) -> &str {
        match self {
            WindowLabel::TerminalShell(label) => label.foreground_activity.display_text(),
            WindowLabel::FirefoxTab(reported_page) => &reported_page.window_title,
            WindowLabel::BrowserTab(page)
            | WindowLabel::EditorFile(page)
            | WindowLabel::MailFolder(page) => page.subject(),
            WindowLabel::Titled(title) => title,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::shell_label::ForegroundActivity;

    fn shell_running(command_line: &str) -> TerminalShellLabel {
        TerminalShellLabel {
            working_location: WorkingLocation::LocalDirectory("sottomano".to_owned()),
            foreground_activity: ForegroundActivity::ShellCommand {
                command_line: command_line.to_owned(),
            },
        }
    }

    fn shell_idle_in(directory: &str) -> WindowLabel {
        WindowLabel::TerminalShell(TerminalShellLabel {
            working_location: WorkingLocation::LocalDirectory(directory.to_owned()),
            foreground_activity: ForegroundActivity::ShellPrompt {
                shell_name: "nu".to_owned(),
            },
        })
    }

    #[test]
    fn running_and_idle_shells_in_one_directory_share_a_group_key() {
        let running = WindowLabel::TerminalShell(shell_running("cargo"));
        let idle = shell_idle_in("sottomano");
        assert_eq!(running.group_key(), idle.group_key());
        assert_ne!(running.group_key(), shell_idle_in("nix").group_key());
        assert_eq!(idle.subject_text(), "nu");
    }
}
