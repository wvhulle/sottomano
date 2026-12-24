mod hover_state_reports;

use std::slice::from_ref;

use corredo::popovers::NestedMenuOpenTrigger;
use iced::{
    Element, Event, Length, Rectangle, Size, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        layout::{Limits, Node},
        mouse, overlay, renderer,
        widget::{Operation, Tree, tree},
    },
};

use self::hover_state_reports::HoverState;
use crate::hover_cards::{HoverCardMessage, HoverTarget, PointerPresence};

pub fn hoverable<'view, M: 'view>(
    opening: NestedMenuOpenTrigger,
    content: Element<'view, M>,
    target: HoverTarget,
    wrap: impl Fn(HoverCardMessage) -> M + 'view,
) -> Element<'view, M> {
    Element::new(HoverArea {
        content,
        target,
        opening,
        wrap: Box::new(wrap),
    })
}

struct HoverArea<'view, M> {
    content: Element<'view, M>,
    target: HoverTarget,
    opening: NestedMenuOpenTrigger,
    wrap: Box<dyn Fn(HoverCardMessage) -> M + 'view>,
}

impl<M> Widget<M, iced::Theme, iced::Renderer> for HoverArea<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<HoverState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(HoverState::from(self.target.clone()))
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
        cursor: mouse::Cursor,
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

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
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

        let state: &mut HoverState = tree.state.downcast_mut();
        if let Some(exit) = self.exit_of_replaced_target(state) {
            shell.publish(exit);
        }
        let anchor = layout.bounds();
        let pointer_presence = if cursor.is_over(anchor) {
            PointerPresence::PointedAt
        } else {
            PointerPresence::NotPointedAt
        };
        if let Some(laid_out) = self.laid_out_anchor(state, pointer_presence, anchor, viewport) {
            shell.publish(laid_out);
        }
        if self.opening == NestedMenuOpenTrigger::Press
            && pointer_presence == PointerPresence::PointedAt
            && !shell.is_event_captured()
            && matches!(
                event,
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            )
        {
            state.pointer_presence = PointerPresence::PointedAt;
            shell.publish(self.menu_handle_pressed());
            shell.capture_event();
            return;
        }
        if let Some(message) = self.on_hover_change(state, pointer_presence) {
            shell.publish(message);
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.custom(None, layout.bounds(), &mut self.target);
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let content_interaction = self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        );
        if self.opening == NestedMenuOpenTrigger::Press && cursor.is_over(layout.bounds()) {
            match content_interaction {
                mouse::Interaction::None => mouse::Interaction::Pointer,
                child_interaction => child_interaction,
            }
        } else {
            content_interaction
        }
    }

    fn overlay<'tree>(
        &'tree mut self,
        tree: &'tree mut Tree,
        layout: Layout<'tree>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'tree, M, iced::Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}
