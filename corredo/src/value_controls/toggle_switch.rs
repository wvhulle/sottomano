use iced::{
    Border, Color, Element, Length, Point, Rectangle, Size, Theme,
    advanced::{
        Layout, Renderer as _, Widget,
        layout::{Limits, Node},
        renderer::{self, Quad},
        widget::Tree,
    },
    border::Radius,
    mouse::Cursor,
    widget::{toggler, toggler::Status},
};

use crate::{
    quad_shapes::{CircleQuad, QuadOutline},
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

impl<Message> Widget<Message, Theme, iced::Renderer> for ToggleSwitch {
    fn size(&self) -> Size<Length> {
        Size::new(
            Length::Fixed(2.0 * self.size_px),
            Length::Fixed(self.size_px),
        )
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &iced::Renderer, limits: &Limits) -> Node {
        Node::new(limits.resolve(
            Length::Fixed(2.0 * self.size_px),
            Length::Fixed(self.size_px),
            Size::ZERO,
        ))
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let track_outline = track_outline(theme, self.toggle_position, self.outline_width);
        renderer.fill_quad(
            Quad {
                bounds,
                border: Border {
                    color: track_outline.color.scale_alpha(self.opacity),
                    width: track_outline.width,
                    radius: Radius::new(bounds.height / 2.0),
                },
                ..Quad::default()
            },
            track_color(theme, self.toggle_position, self.response).scale_alpha(self.opacity),
        );
        let knob_inset = (toggler::default(
            theme,
            Status::Active {
                is_toggled: self.toggle_position == TogglePosition::On,
            },
        )
        .padding_ratio
            * bounds.height)
            .round();
        let knob_radius = bounds.height / 2.0 - knob_inset;
        let knob_centre_x = match self.toggle_position {
            TogglePosition::On => bounds.x + bounds.width - bounds.height / 2.0,
            TogglePosition::Off => bounds.x + bounds.height / 2.0,
        };
        CircleQuad {
            centre: Point::new(knob_centre_x, bounds.center_y()),
            radius: knob_radius,
        }
        .draw(
            renderer,
            knob_color(theme, self.toggle_position, self.response).scale_alpha(self.opacity),
            QuadOutline::NONE,
        );
    }
}

impl<'view, Message: 'view> From<ToggleSwitch> for Element<'view, Message> {
    fn from(switch: ToggleSwitch) -> Self {
        Element::new(switch)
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
