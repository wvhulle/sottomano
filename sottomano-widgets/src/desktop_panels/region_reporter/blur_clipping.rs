use core::{any::Any, slice};

use iced::{
    Element, Event, Length, Rectangle, Size, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        layout::{Limits, Node},
        mouse, overlay, renderer,
        widget::{
            Id, Operation, Tree,
            operation::{Focusable, Scrollable, TextInput},
        },
    },
    mouse::Cursor,
};
use iced_exwlshell::{BlurRegions, reexport::BlurRegion};

pub fn blur_clipped_to_bounds<'view, Message: 'view>(
    content: impl Into<Element<'view, Message>>,
) -> Element<'view, Message> {
    Element::new(BlurClippedToBounds {
        content: content.into(),
    })
}

struct BlurClippedToBounds<'view, Message> {
    content: Element<'view, Message>,
}

struct BlurClippingOperation<'operation> {
    forwarded: &'operation mut dyn Operation,
    visible_bounds: Rectangle,
}

fn clipped_blur_row(blur_row: BlurRegion, visible_bounds: Rectangle) -> BlurRegion {
    if blur_row == BlurRegion::default() {
        return blur_row;
    }
    let left = blur_row.x.max(visible_bounds.x.floor() as i32);
    let top = blur_row.y.max(visible_bounds.y.floor() as i32);
    let right = (blur_row.x + blur_row.width)
        .min((visible_bounds.x + visible_bounds.width).ceil() as i32);
    let bottom = (blur_row.y + blur_row.height)
        .min((visible_bounds.y + visible_bounds.height).ceil() as i32);
    BlurRegion {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }
}

fn clipped_blur_rows(blur_rows: &[BlurRegion], visible_bounds: Rectangle) -> Vec<BlurRegion> {
    blur_rows
        .iter()
        .map(|blur_row| clipped_blur_row(*blur_row, visible_bounds))
        .filter(|blur_row| {
            *blur_row == BlurRegion::default() || (blur_row.width > 0 && blur_row.height > 0)
        })
        .collect()
}

impl Operation for BlurClippingOperation<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let visible_bounds = self.visible_bounds;
        self.forwarded.traverse(&mut |forwarded| {
            operate(&mut BlurClippingOperation {
                forwarded,
                visible_bounds,
            });
        });
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        self.forwarded.container(id, bounds);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        self.forwarded
            .scrollable(id, bounds, content_bounds, translation, state);
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        self.forwarded.focusable(id, bounds, state);
    }

    fn text_input(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn TextInput) {
        self.forwarded.text_input(id, bounds, state);
    }

    fn text(&mut self, id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.forwarded.text(id, bounds, text);
    }

    fn custom(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
        if let Some(BlurRegions(blur_rows)) = state.downcast_mut::<BlurRegions>() {
            let mut clipped = BlurRegions(clipped_blur_rows(blur_rows, self.visible_bounds));
            self.forwarded.custom(id, bounds, &mut clipped);
            return;
        }
        self.forwarded.custom(id, bounds, state);
    }
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for BlurClippedToBounds<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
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
            layout,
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
            layout,
            renderer,
            &mut BlurClippingOperation {
                forwarded: operation,
                visible_bounds: layout.bounds(),
            },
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
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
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
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'tree>(
        &'tree mut self,
        tree: &'tree mut Tree,
        layout: Layout<'tree>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'tree, Message, iced::Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

#[cfg(test)]
mod tests {
    use iced::Rectangle;
    use iced_exwlshell::reexport::BlurRegion;

    use super::clipped_blur_rows;

    #[test]
    fn rows_outside_the_visible_bounds_are_dropped_and_the_terminator_kept() {
        let visible_bounds = Rectangle {
            x: 100.0,
            y: 0.0,
            width: 200.0,
            height: 24.0,
        };
        let straddling = BlurRegion {
            x: 80,
            y: 5,
            width: 60,
            height: 1,
        };
        let scrolled_away = BlurRegion {
            x: 320,
            y: 5,
            width: 40,
            height: 1,
        };
        let clipped = clipped_blur_rows(
            &[straddling, scrolled_away, BlurRegion::default()],
            visible_bounds,
        );
        assert_eq!(
            clipped,
            [
                BlurRegion {
                    x: 100,
                    y: 5,
                    width: 40,
                    height: 1,
                },
                BlurRegion::default(),
            ]
        );
    }
}
