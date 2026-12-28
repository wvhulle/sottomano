use corredo::transitions::transition;
use iced::{Animation, Element};
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_shell_themes::palette_theme::palette_theme;
use sottomano_surfaces::notification_toasts::{
    ToastSurfaceStyle,
    typing_under_cards::{BackgroundFade, background_fade_on, fading_animation},
};

use crate::{desktop_shell::DesktopShell, shell_message::ShellInteraction};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn toast_surface_view<'view>(
        &'view self,
        output: &'view str,
    ) -> Element<'view, ShellInteraction> {
        let fade_duration = self.config.theme.transition_duration;
        transition(
            self.typing_under_cards.background_fade,
            move || fading_animation(BackgroundFade::Unfaded, fade_duration),
            move |fading: &Animation<BackgroundFade>, now| -> Element<'view, ShellInteraction> {
                Element::from(
                    self.notifications.anchored_toasts(
                        output,
                        &self.icon_catalog,
                        &self.config,
                        *palette_theme(&self.config.theme.palette).extended_palette(),
                        ToastSurfaceStyle {
                            notification_appearance: self
                                .panel_contents
                                .panel_menus
                                .bottom_start
                                .settings
                                .shell_settings
                                .notification_popups
                                .appearance(),
                            panel_appearance: self
                                .panel_contents
                                .panel_menus
                                .bottom_start
                                .settings
                                .shell_settings
                                .panels
                                .layer
                                .appearance(),
                            panel_clearance: self.panel_clearance(output),
                            background_fade: background_fade_on(
                                output,
                                &self.compositor,
                                fading,
                                now,
                                &self.config.notification_toasts.while_typing,
                            ),
                        },
                        self.clock,
                    ),
                )
                .map(ShellInteraction::Notification)
            },
        )
        .into()
    }
}
