use std::slice::from_ref;

use iced::{
    Element, Event, Length, Point, Rectangle, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        layout::{Limits, Node},
        mouse, overlay, renderer,
        widget::{Operation, Tree},
    },
    keyboard::{self, Key, Modifiers, key::Named},
    mouse::{Button, Cursor},
};

use super::keyboard_moves::MenuKeyMoves;
use crate::popovers::MenuRowEmphasis;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DeeperArrow {
    Right,
    Left,
}

enum KeyResponse<Message> {
    MovesCursor {
        moves: MenuKeyMoves<Message>,
        deeper_arrow: DeeperArrow,
    },
    ClicksRow,
}

struct MenuKeyHandler<'view, Message> {
    content: Element<'view, Message>,
    response: KeyResponse<Message>,
}

pub(super) fn moved_by_keyboard<'view, Message: Clone + 'view>(
    content: Element<'view, Message>,
    moves: MenuKeyMoves<Message>,
    deeper_arrow: DeeperArrow,
) -> Element<'view, Message> {
    Element::new(MenuKeyHandler {
        content,
        response: KeyResponse::MovesCursor {
            moves,
            deeper_arrow,
        },
    })
}

pub(super) fn activated_by_keyboard<'view, Message: Clone + 'view>(
    body: Element<'view, Message>,
    emphasis: MenuRowEmphasis,
) -> Element<'view, Message> {
    match emphasis {
        MenuRowEmphasis::Selected => Element::new(MenuKeyHandler {
            content: body,
            response: KeyResponse::ClicksRow,
        }),
        MenuRowEmphasis::Plain | MenuRowEmphasis::Opened | MenuRowEmphasis::Unavailable => body,
    }
}

fn unmodified_named_key(event: &Event) -> Option<Named> {
    let Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(named),
        modifiers,
        ..
    }) = event
    else {
        return None;
    };
    let chord_modifiers = Modifiers::CTRL | Modifiers::ALT | Modifiers::LOGO;
    modifiers
        .intersection(chord_modifiers)
        .is_empty()
        .then_some(*named)
}

impl<Message: Clone> MenuKeyHandler<'_, Message> {
    fn click_leading_edge(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = content_layout(layout).bounds();
        let leading_point = Point::new(bounds.x + bounds.height / 2.0, bounds.center_y());
        [
            mouse::Event::ButtonPressed(Button::Left),
            mouse::Event::ButtonReleased(Button::Left),
        ]
        .into_iter()
        .for_each(|click_half| {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                &Event::Mouse(click_half),
                content_layout(layout),
                Cursor::Available(leading_point),
                renderer,
                clipboard,
                shell,
                viewport,
            );
        });
        shell.capture_event();
    }
}

impl<Message: Clone> Widget<Message, Theme, iced::Renderer> for MenuKeyHandler<'_, Message> {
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
        let pressed_key = unmodified_named_key(event);
        if matches!(self.response, KeyResponse::ClicksRow)
            && matches!(pressed_key, Some(Named::Enter | Named::Space))
        {
            self.click_leading_edge(tree, layout, renderer, clipboard, shell, viewport);
            return;
        }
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
        let KeyResponse::MovesCursor {
            moves,
            deeper_arrow,
        } = &self.response
        else {
            return;
        };
        let Some(named) = pressed_key else {
            return;
        };
        if shell.is_event_captured() {
            return;
        }
        let messages = match named {
            Named::ArrowUp => &moves.up,
            Named::ArrowDown => &moves.down,
            Named::Enter | Named::Space => &moves.into,
            Named::ArrowRight => match deeper_arrow {
                DeeperArrow::Right => &moves.into,
                DeeperArrow::Left => &moves.out,
            },
            Named::ArrowLeft => match deeper_arrow {
                DeeperArrow::Right => &moves.out,
                DeeperArrow::Left => &moves.into,
            },
            _ => return,
        };
        if messages.is_empty() {
            return;
        }
        messages
            .iter()
            .cloned()
            .for_each(|message| shell.publish(message));
        shell.capture_event();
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

fn content_layout(layout: Layout<'_>) -> Layout<'_> {
    layout
        .children()
        .next()
        .expect("a menu key handler lays out its content")
}
