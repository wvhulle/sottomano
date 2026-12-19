use sottomano_compositor_model::{
    compositor_window_facts::{WindowAppId, WindowPid, WindowTitle},
    compositor_window_state::CompositorWindow,
};
use sottomano_ctl::{browser_page_reports::BrowserProcessId, browser_window_marker::MarkedTitle};

use super::firefox_title_brands;

pub struct FirefoxWindow<'window> {
    window: &'window CompositorWindow,
    pub app_id: &'window str,
    pub browser_pid: BrowserProcessId,
    pub title_brands: &'static [&'static str],
    pub title: MarkedTitle<'window>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotFirefoxWindow {
    #[error("the window belongs to another app")]
    OtherApp,
    #[error("the window reports no process")]
    Pidless,
    #[error("the window has no title")]
    Untitled,
}

impl<'window> TryFrom<&'window CompositorWindow> for FirefoxWindow<'window> {
    type Error = NotFirefoxWindow;

    fn try_from(window: &'window CompositorWindow) -> Result<Self, NotFirefoxWindow> {
        let WindowAppId::Reported(app_id) = &window.app_id else {
            return Err(NotFirefoxWindow::OtherApp);
        };
        let title_brands = firefox_title_brands(app_id).ok_or(NotFirefoxWindow::OtherApp)?;
        let WindowPid::Reported(browser_pid) = window.pid else {
            return Err(NotFirefoxWindow::Pidless);
        };
        let WindowTitle::Titled(raw_title) = &window.title else {
            return Err(NotFirefoxWindow::Untitled);
        };
        Ok(FirefoxWindow {
            window,
            app_id,
            browser_pid: BrowserProcessId(browser_pid),
            title_brands,
            title: MarkedTitle::from(raw_title.as_str()),
        })
    }
}

impl AsRef<CompositorWindow> for FirefoxWindow<'_> {
    fn as_ref(&self) -> &CompositorWindow {
        self.window
    }
}
