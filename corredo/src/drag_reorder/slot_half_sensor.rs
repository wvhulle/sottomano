use std::slice::from_ref;

use iced::{
    Element, Event, Length, Point, Rectangle, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        layout::{Limits, Node},
        mouse, overlay, renderer,
        widget::{Operation, Tree, tree},
    },
    mouse::Cursor,
};

use crate::orientation::Axis;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotHalf {
    Leading,
    Trailing,
}

impl SlotHalf {
    fn pointed_half(cursor: Point, bounds: Rectangle, running_axis: Axis) -> Self {
        let past_midpoint = match running_axis {
            Axis::Horizontal => cursor.x > bounds.center_x(),
            Axis::Vertical => cursor.y > bounds.center_y(),
        };
        if past_midpoint {
            SlotHalf::Trailing
        } else {
            SlotHalf::Leading
        }
    }
}

pub(crate) enum HalfReporting<Message> {
    Silent,
    Reporting { leading: Message, trailing: Message },
}

pub(crate) struct SlotHalfSensor<'view, Message> {
    content: Element<'view, Message>,
    position: usize,
    running_axis: Axis,
    reporting: HalfReporting<Message>,
}

impl<'view, Message> SlotHalfSensor<'view, Message> {
    pub(crate) fn new(
        content: Element<'view, Message>,
        position: usize,
        running_axis: Axis,
        reporting: HalfReporting<Message>,
    ) -> Self {
        Self {
            content,
            position,
            running_axis,
            reporting,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PointedHalf {
    position: usize,
    half: SlotHalf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReportedHalf {
    Unreported,
    Reported(PointedHalf),
}

impl<Message: Clone> Widget<Message, Theme, iced::Renderer> for SlotHalfSensor<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ReportedHalf>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ReportedHalf::Unreported)
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let content = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        Node::with_children(content.size(), vec![content])
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            content_layout(layout),
            cursor,
            viewport,
        );
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget_mut().operate(
            &mut tree.children[0],
            content_layout(layout),
            renderer,
            operation,
        );
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            content_layout(layout),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let Event::Mouse(mouse::Event::CursorMoved { .. }) = event else {
            return;
        };
        let HalfReporting::Reporting { leading, trailing } = &self.reporting else {
            return;
        };
        let reported = tree.state.downcast_mut::<ReportedHalf>();
        let bounds = layout.bounds();
        let Some(cursor_position) = cursor.position_over(bounds) else {
            *reported = ReportedHalf::Unreported;
            return;
        };
        let pointed = PointedHalf {
            position: self.position,
            half: SlotHalf::pointed_half(cursor_position, bounds, self.running_axis),
        };
        if *reported == ReportedHalf::Reported(pointed) {
            return;
        }
        *reported = ReportedHalf::Reported(pointed);
        shell.publish(match pointed.half {
            SlotHalf::Leading => leading.clone(),
            SlotHalf::Trailing => trailing.clone(),
        });
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            content_layout(layout),
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'overlay>(
        &'overlay mut self,
        tree: &'overlay mut Tree,
        layout: Layout<'overlay>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'overlay, Message, Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            content_layout(layout),
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'view, Message: Clone + 'view> From<SlotHalfSensor<'view, Message>>
    for Element<'view, Message>
{
    fn from(slot_half_sensor: SlotHalfSensor<'view, Message>) -> Self {
        Element::new(slot_half_sensor)
    }
}

fn content_layout(layout: Layout<'_>) -> Layout<'_> {
    layout
        .children()
        .next()
        .expect("a slot half sensor lays out its content")
}
