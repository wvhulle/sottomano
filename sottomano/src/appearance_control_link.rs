use iced::Task;
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_ctl::color_scheme_switch::ColorScheme;
use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_surfaces::shell_theme::configured_theme::configured_theme;
use sottomano_system_readings::desktop_notifications::appearance_requests::{
    AppearanceRequest, AppearanceStatus, AppearanceStatusPublisher, SchemeReading,
};
use sottomano_toml_config::theme::base16_scheme::PaletteVariants;
use sottomano_top_end_zone::{
    TopEndMessage,
    display_menu::{dark_mode_group::DarkModeMessage, menu_routing::DisplayMenuMessage},
};

use crate::{desktop_shell::DesktopShell, shell_message::Message};

pub(crate) enum AppearanceStatusLink {
    Unpublished,
    Publishing(AppearanceStatusPublisher),
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn adopt_appearance_status_publisher(
        &mut self,
        publisher: AppearanceStatusPublisher,
    ) -> Task<Message> {
        self.appearance_status_link = AppearanceStatusLink::Publishing(publisher);
        let current_status = self
            .panel_contents
            .panel_menus
            .top_end
            .display
            .dark_mode_group
            .published_status;
        self.publish_appearance_status(current_status)
    }

    pub(crate) fn publish_appearance_status(&self, status: AppearanceStatus) -> Task<Message> {
        let AppearanceStatusLink::Publishing(publisher) = &self.appearance_status_link else {
            return Task::none();
        };
        let publisher = publisher.clone();
        Task::future(async move {
            if let Err(publish_failure) = publisher.publish(status).await {
                tracing::warn!("appearance control: publish status: {publish_failure}");
            }
        })
        .discard()
    }

    pub(crate) fn follow_appearance_status(&mut self, status: AppearanceStatus) -> Task<Message> {
        self.retheme_for_scheme(status.scheme);
        self.publish_appearance_status(status)
    }

    pub(crate) fn retheme_for_scheme(&mut self, scheme: SchemeReading) {
        let SchemeReading::Read(scheme) = scheme else {
            return;
        };
        let PaletteVariants::FollowColorScheme { dark, light } =
            &self.config.theme.palette_variants
        else {
            return;
        };
        self.config.theme.palette = match scheme {
            ColorScheme::Dark => dark.as_ref().clone(),
            ColorScheme::Light => light.as_ref().clone(),
        };
        self.theme = configured_theme(&self.config.theme.palette);
    }

    pub(crate) fn follow_appearance_request(
        &mut self,
        request: AppearanceRequest,
    ) -> Task<Message> {
        self.update_panel_menus(PanelMenusMessage::TopEnd(TopEndMessage::Display(
            DisplayMenuMessage::DarkMode(DarkModeMessage::Requested(request)),
        )))
    }
}
