use iced::{
    Border, Element, Length, Point, Rectangle, Size, Theme,
    advanced::{
        Layout, Renderer as _, Widget,
        layout::{Limits, Node},
        renderer::{self, Quad},
        widget::Tree,
    },
    border::Radius,
    mouse::Cursor,
};

use crate::{orientation::Axis, theming::ThemedColor};

pub struct SegmentMarker {
    pub color: ThemedColor<'static>,
    pub length: f32,
}

pub struct ColorSegmentTrack {
    markers: Vec<SegmentMarker>,
    segment_thickness: f32,
    axis: Axis,
}

impl ColorSegmentTrack {
    #[must_use]
    pub fn new(markers: Vec<SegmentMarker>, segment_thickness: f32, axis: Axis) -> Self {
        Self {
            markers,
            segment_thickness,
            axis,
        }
    }

    #[must_use]
    pub fn view<'view, Message: 'view>(self) -> Element<'view, Message> {
        Element::new(self)
    }

    fn occupied_length(&self) -> f32 {
        let marker_lengths: f32 = self.markers.iter().map(|marker| marker.length).sum();
        let gap_lengths: f32 = self
            .markers
            .iter()
            .skip(1)
            .map(|_| self.segment_thickness)
            .sum();
        marker_lengths + gap_lengths
    }

    fn track_size(&self) -> Size<Length> {
        let thickness = Length::Fixed(self.segment_thickness);
        let running_length = Length::Fixed(self.occupied_length());
        match self.axis {
            Axis::Vertical => Size::new(thickness, running_length),
            Axis::Horizontal => Size::new(running_length, thickness),
        }
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for ColorSegmentTrack {
    fn size(&self) -> Size<Length> {
        self.track_size()
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &iced::Renderer, limits: &Limits) -> Node {
        let track_size = self.track_size();
        Node::new(limits.resolve(track_size.width, track_size.height, Size::ZERO))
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
        let track_length = match self.axis {
            Axis::Vertical => bounds.height,
            Axis::Horizontal => bounds.width,
        };
        let thickness = self.segment_thickness;
        let leading = (track_length - self.occupied_length()) / 2.0;
        self.markers.iter().fold(leading, |along, marker| {
            let segment_bounds = match self.axis {
                Axis::Vertical => Rectangle::new(
                    Point::new(bounds.x, bounds.y + along),
                    Size::new(thickness, marker.length),
                ),
                Axis::Horizontal => Rectangle::new(
                    Point::new(bounds.x + along, bounds.y),
                    Size::new(marker.length, thickness),
                ),
            };
            renderer.fill_quad(
                Quad {
                    bounds: segment_bounds,
                    border: Border {
                        radius: Radius::new(thickness / 2.0),
                        ..Border::default()
                    },
                    snap: false,
                    ..Quad::default()
                },
                (marker.color)(theme),
            );
            along + marker.length + thickness
        });
    }
}
