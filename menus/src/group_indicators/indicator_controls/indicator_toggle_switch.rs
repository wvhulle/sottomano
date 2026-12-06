use corredo::value_controls::{SwitchResponse, TogglePosition, toggle_switch};
use iced::Element;
use sottomano_toml_config::Config;

use crate::group_indicators::toggle_control::SwitchPosition;

#[must_use]
pub fn indicator_toggle_switch<'view, Message: 'view>(
    config: &Config,
    switch_position: SwitchPosition,
    response: SwitchResponse,
) -> Element<'view, Message> {
    toggle_switch(
        match switch_position {
            SwitchPosition::On => TogglePosition::On,
            SwitchPosition::Off => TogglePosition::Off,
        },
        config.theme.line_widths.outlines_and_dividers,
    )
    .size(config.theme.font.icon_size_px)
    .response(response)
    .into()
}
