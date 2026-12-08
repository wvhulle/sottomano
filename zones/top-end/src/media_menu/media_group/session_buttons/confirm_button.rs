use corredo::press_actions::{ConfirmButton, ConfirmButtonIcons};
use iced::Element;
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_toml_config::Config;

#[allow(clippy::too_many_arguments)]
pub fn configured_confirm_button<'view, Message: 'view + Clone>(
    button: &ConfirmButton,
    config: &Config,
    idle_glyph: Phosphor,
    on_press: Message,
    on_cancel: Message,
) -> Element<'view, Message> {
    let size = config.theme.font.icon_size_px;
    let tinted_icon =
        |glyph: Phosphor, state: StatusLook| IconGlyph::from(glyph).view(size, state.glyph_color());
    let idle_state = StatusLook {
        activity: Activity::Off,
        ..StatusLook::default()
    };
    button.view(
        ConfirmButtonIcons {
            idle: tinted_icon(
                idle_glyph.with_weight(idle_state.activity.weight()),
                idle_state,
            ),
            confirm: tinted_icon(
                Phosphor::Check(Weight::Bold),
                StatusLook {
                    activity: Activity::Pending,
                    ..StatusLook::default()
                },
            ),
            cancel: tinted_icon(
                Phosphor::X(Weight::Regular),
                StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
            ),
        },
        config.theme.spacing.item_gap,
        on_press,
        on_cancel,
    )
}
