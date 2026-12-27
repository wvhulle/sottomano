use std::slice::from_ref;

use iced::{
    Element, Event, Length, Rectangle, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        layout::{Limits, Node},
        mouse, overlay, renderer,
        widget::{Operation, Tree, tree},
    },
    mouse::Cursor,
};

use super::scroll_steps::{ScrollStepAccumulator, scroll_steps};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScrollStep {
    Backward,
    Forward,
}

type StepMessage<'view, Message> = Box<dyn Fn(ScrollStep) -> Option<Message> + 'view>;

pub(crate) struct ScrollStepper<'view, Message> {
    content: Element<'view, Message>,
    on_step: StepMessage<'view, Message>,
}

impl<'view, Message> ScrollStepper<'view, Message> {
    pub(crate) fn new(
        content: Element<'view, Message>,
        on_step: impl Fn(ScrollStep) -> Option<Message> + 'view,
    ) -> Self {
        Self {
            content,
            on_step: Box::new(on_step),
        }
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for ScrollStepper<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ScrollStepAccumulator>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ScrollStepAccumulator::default())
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
        if shell.is_event_captured() || !cursor.is_over(layout.bounds()) {
            return;
        }
        let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event else {
            return;
        };
        let accumulator = tree.state.downcast_mut::<ScrollStepAccumulator>();
        let Some(steps) = scroll_steps(accumulator, *delta) else {
            return;
        };
        let step = if steps > 0.0 {
            ScrollStep::Backward
        } else {
            ScrollStep::Forward
        };
        if let Some(message) = (self.on_step)(step) {
            shell.publish(message);
            shell.capture_event();
        }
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
            layout
                .children()
                .next()
                .expect("a wheel stepper lays out its content"),
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'view, Message: 'view> From<ScrollStepper<'view, Message>> for Element<'view, Message> {
    fn from(scroll_stepper: ScrollStepper<'view, Message>) -> Self {
        Element::new(scroll_stepper)
    }
}

fn content_layout(layout: Layout<'_>) -> Layout<'_> {
    layout
        .children()
        .next()
        .expect("a wheel stepper lays out its content")
}
