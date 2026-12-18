use iced::{
    Color, Element, Theme,
    widget::{toggler, toggler::Status},
};

use crate::{
    quad_shapes::QuadOutline,
    theming::{
        background_strong_color, background_weak_color, secondary_text_color, success_color,
        text_color, unlit_track_outline,
    },
};

const DEFAULT_SWITCH_SIZE_PX: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TogglePosition {
    On,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchResponse {
    Pressable,
    Inert,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToggleSwitch {
    toggle_position: TogglePosition,
    response: SwitchResponse,
    size_px: f32,
    opacity: f32,
    outline_width: f32,
}

#[must_use]
pub fn toggle_switch(toggle_position: TogglePosition, outline_width: f32) -> ToggleSwitch {
    ToggleSwitch {
        toggle_position,
        response: SwitchResponse::Pressable,
        size_px: DEFAULT_SWITCH_SIZE_PX,
        opacity: 1.0,
        outline_width,
    }
}

impl ToggleSwitch {
    #[must_use]
    pub fn size(self, size_px: f32) -> Self {
        Self { size_px, ..self }
    }

    #[must_use]
    pub fn opacity(self, opacity: f32) -> Self {
        Self { opacity, ..self }
    }

    #[must_use]
    pub fn response(self, response: SwitchResponse) -> Self {
        Self { response, ..self }
    }
}

impl<'view, Message: 'view> From<ToggleSwitch> for Element<'view, Message> {
    fn from(switch: ToggleSwitch) -> Self {
        let ToggleSwitch {
            toggle_position,
            response,
            size_px,
            opacity,
            outline_width,
        } = switch;
        toggler(toggle_position == TogglePosition::On)
            .size(size_px)
            .style(move |theme, _status| {
                switch_style(theme, toggle_position, response, opacity, outline_width)
            })
            .into()
    }
}

fn switch_style(
    theme: &Theme,
    toggle_position: TogglePosition,
    response: SwitchResponse,
    opacity: f32,
    outline_width: f32,
) -> toggler::Style {
    let knob_color = knob_color(theme, toggle_position, response);
    let track_outline = track_outline(theme, toggle_position, outline_width);
    toggler::Style {
        background: track_color(theme, toggle_position, response)
            .scale_alpha(opacity)
            .into(),
        background_border_width: track_outline.width,
        background_border_color: track_outline.color.scale_alpha(opacity),
        foreground: knob_color.scale_alpha(opacity).into(),
        ..toggler::default(
            theme,
            Status::Active {
                is_toggled: toggle_position == TogglePosition::On,
            },
        )
    }
}

pub(super) fn knob_color(
    theme: &Theme,
    toggle_position: TogglePosition,
    response: SwitchResponse,
) -> Color {
    match (toggle_position, response) {
        (TogglePosition::On, SwitchResponse::Pressable) => {
            theme.extended_palette().success.base.text
        }
        (TogglePosition::On, SwitchResponse::Inert) => theme.extended_palette().success.weak.text,
        (TogglePosition::Off, SwitchResponse::Pressable) => text_color(theme),
        (TogglePosition::Off, SwitchResponse::Inert) => secondary_text_color(theme),
    }
}

pub(super) fn track_color(
    theme: &Theme,
    toggle_position: TogglePosition,
    response: SwitchResponse,
) -> Color {
    match response {
        SwitchResponse::Pressable => match toggle_position {
            TogglePosition::On => success_color(theme),
            TogglePosition::Off => background_strong_color(theme),
        },
        SwitchResponse::Inert => match toggle_position {
            TogglePosition::On => theme.extended_palette().success.weak.color,
            TogglePosition::Off => background_weak_color(theme),
        },
    }
}

pub(super) fn track_outline(
    theme: &Theme,
    toggle_position: TogglePosition,
    outline_width: f32,
) -> QuadOutline {
    match toggle_position {
        TogglePosition::On => QuadOutline::NONE,
        TogglePosition::Off => QuadOutline::from(unlit_track_outline(theme, outline_width)),
    }
}
