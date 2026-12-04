use std::sync::Weak;

use iced::{
    Element, Event, Length, Rectangle, Size,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        layout::{Limits, Node},
        mouse, renderer,
        widget::Tree,
    },
    window,
};

#[must_use]
pub fn dropped_anchor_watch<'view, Message: Clone + 'view>(
    presence: Weak<()>,
    on_dropped: Message,
) -> Element<'view, Message> {
    Element::new(DroppedAnchorWatch {
        presence,
        on_dropped,
    })
}

struct DroppedAnchorWatch<Message> {
    presence: Weak<()>,
    on_dropped: Message,
}

impl<Message: Clone> Widget<Message, iced::Theme, iced::Renderer> for DroppedAnchorWatch<Message> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &iced::Renderer, _limits: &Limits) -> Node {
        Node::new(Size::ZERO)
    }

    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if matches!(event, Event::Window(window::Event::RedrawRequested(_)))
            && self.presence.strong_count() == 0
        {
            shell.publish(self.on_dropped.clone());
        }
    }
}
