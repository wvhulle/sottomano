use std::{mem, sync::Arc};

use iced::{Task, font};
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_surfaces::{
    notification_toasts::{ongoing_toast::OngoingKey, toast_updates::StoppedChangeWatch},
    shell_theme::{
        configured_theme::configured_theme, themed_text::point_generic_font_families_at,
    },
};
use sottomano_system_readings::{
    blocking_background_work::blocking, source_loops::ChangeWatchFailure,
};
use sottomano_toml_config::{Config, LoadError, theme::Theme};

use crate::{desktop_shell::DesktopShell, shell_message::Message};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn reload_config(&self) -> Task<Message> {
        let file = self.config_file.clone();
        Task::future(blocking("config reload", move || Some(file.load()))).and_then(|loaded| {
            Task::done(Message::ConfigLoaded(
                loaded.map(Box::new).map_err(Arc::new),
            ))
        })
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn adopt_config(&mut self, config: Config) -> Task<Message> {
        self.typing_under_cards
            .adopt_config(&config.overlay_surfaces);
        let previous = mem::replace(&mut self.config, config);
        let pairing_restarted =
            if previous.output_windows.agents == self.config.output_windows.agents {
                Task::none()
            } else {
                self.restart_window_pairing()
            };
        let reheat_action =
            self.panel_contents
                .reheat_switch_heat(&self.config, &self.compositor, self.clock);
        let reheated = self.apply_node_action(reheat_action);
        self.theme = configured_theme(&self.config.theme.palette);
        let current_scheme = self
            .panel_contents
            .panel_menus
            .top_end
            .display
            .dark_mode_group
            .published_status
            .scheme;
        self.retheme_for_scheme(current_scheme);
        Task::batch([
            self.notifications
                .withdraw_ongoing(&OngoingKey::ConfigFile, &self.config, self.clock.instant)
                .map(Message::from),
            self.adopt_fonts(&previous.theme),
            self.adopt_panel_geometry(&previous),
            reheated,
            pairing_restarted,
        ])
    }

    pub(crate) fn adopt_fonts(&mut self, previous: &Theme) -> Task<Message> {
        let theme = &self.config.theme;
        if theme.font.data == previous.font.data
            && theme.monospace_font.family == previous.monospace_font.family
        {
            return Task::none();
        }
        point_generic_font_families_at(theme);
        font::load(self.config.theme.font.data.to_vec()).map(|loaded| {
            if let Err(e) = loaded {
                tracing::warn!("config reload: font not loaded: {e:?}");
            }
            Message::Redraw
        })
    }

    pub(crate) fn adopt_panel_geometry(&mut self, previous: &Config) -> Task<Message> {
        let unchanged = self.config.desktop_panels == previous.desktop_panels
            && self.config.theme.spacing == previous.theme.spacing
            && (self.config.theme.font.text_size_px - previous.theme.font.text_size_px).abs()
                < f32::EPSILON
            && self.config.indicator_group_layout == previous.indicator_group_layout
            && self.config.group_items == previous.group_items
            && self.config.group_menus == previous.group_menus;
        if unchanged {
            return Task::none();
        }
        Task::batch([self.resize_backdrops(), self.reserve()])
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn show_change_watch_failure(
        &mut self,
        stopped_watch: StoppedChangeWatch,
        watch_failure: &ChangeWatchFailure,
    ) -> Task<Message> {
        tracing::warn!("change watch: {watch_failure}");
        let failure_toast = self.notifications.change_watch_failure_toast(
            stopped_watch,
            watch_failure,
            self.clock.wall,
        );
        self.admit_toast(failure_toast)
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn reject_config(&mut self, error: &LoadError) -> Task<Message> {
        let path = &self.config_file.path;
        tracing::warn!("invalid configuration {}: {error}", path.display());
        let config_error_toast =
            self.notifications
                .config_error_toast(path, error, self.clock.wall);
        self.admit_toast(config_error_toast)
    }
}
