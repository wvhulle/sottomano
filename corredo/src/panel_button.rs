use iced::{
    Element, Event, Length, Point, Rectangle, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        layout::{Limits, Node},
        overlay, renderer,
        widget::{Operation, Tree, tree},
    },
    mouse::{self, Cursor, Interaction},
};

use crate::{
    engagement::Engagement,
    orientation::{Axis, Edge},
    pointer_hover::{PointerHover, hover_over_bounds},
    transitions::ExpansionState,
};

pub struct PanelButton<'view, Message> {
    at_rest: Element<'view, Message>,
    engaged: Element<'view, Message>,
    edge: Edge,
    opened: ExpansionState,
    press: ButtonPress<Message>,
}

enum ButtonPress<Message> {
    Inert,
    Publishes(Message),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ButtonLook {
    AtRest,
    Engaged,
}

impl ButtonLook {
    const fn child_index(self) -> usize {
        match self {
            ButtonLook::AtRest => 0,
            ButtonLook::Engaged => 1,
        }
    }
}

pub fn panel_button<'view, Message>(
    looks: impl Fn(Engagement) -> Element<'view, Message>,
    edge: Edge,
) -> PanelButton<'view, Message> {
    PanelButton {
        at_rest: looks(Engagement::AtRest),
        engaged: looks(Engagement::Engaged),
        edge,
        opened: ExpansionState::Collapsed,
        press: ButtonPress::Inert,
    }
}

impl<'view, Message> PanelButton<'view, Message> {
    #[must_use]
    pub fn opened(self, opened: ExpansionState) -> Self {
        Self { opened, ..self }
    }

    #[must_use]
    pub fn on_press(self, message: Message) -> Self {
        Self {
            press: ButtonPress::Publishes(message),
            ..self
        }
    }

    fn shown_look(&self, tree: &Tree) -> ButtonLook {
        match self.opened {
            ExpansionState::Expanded => ButtonLook::Engaged,
            ExpansionState::Collapsed => match tree.state.downcast_ref::<PointerHover>() {
                PointerHover::Over => ButtonLook::Engaged,
                PointerHover::Outside => ButtonLook::AtRest,
            },
        }
    }

    fn shown_element(&self, look: ButtonLook) -> &Element<'view, Message> {
        match look {
            ButtonLook::AtRest => &self.at_rest,
            ButtonLook::Engaged => &self.engaged,
        }
    }

    fn shown_element_mut(&mut self, look: ButtonLook) -> &mut Element<'view, Message> {
        match look {
            ButtonLook::AtRest => &mut self.at_rest,
            ButtonLook::Engaged => &mut self.engaged,
        }
    }
}

fn centered_in(node: Node, size: Size) -> Node {
    let content = node.size();
    node.move_to(Point::new(
        (size.width - content.width) / 2.0,
        (size.height - content.height) / 2.0,
    ))
}

fn look_layout(layout: Layout<'_>, look: ButtonLook) -> Layout<'_> {
    layout
        .children()
        .nth(look.child_index())
        .expect("a panel button lays out both looks")
}

impl<Message: Clone> Widget<Message, Theme, iced::Renderer> for PanelButton<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<PointerHover>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(PointerHover::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.at_rest), Tree::new(&self.engaged)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.at_rest, &self.engaged]);
    }

    fn size(&self) -> Size<Length> {
        match self.edge.normal_axis() {
            Axis::Vertical => Size::new(Length::Shrink, Length::Fill),
            Axis::Horizontal => Size::new(Length::Shrink, Length::Shrink),
        }
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let look_limits = limits.loose();
        let at_rest_node =
            self.at_rest
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &look_limits);
        let engaged_node =
            self.engaged
                .as_widget_mut()
                .layout(&mut tree.children[1], renderer, &look_limits);
        let looks_size = Size::new(
            at_rest_node.size().width.max(engaged_node.size().width),
            at_rest_node.size().height.max(engaged_node.size().height),
        );
        let button_size = self.size();
        let size = limits.resolve(button_size.width, button_size.height, looks_size);
        Node::with_children(
            size,
            vec![
                centered_in(at_rest_node, size),
                centered_in(engaged_node, size),
            ],
        )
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
        let look = self.shown_look(tree);
        self.shown_element_mut(look).as_widget_mut().update(
            &mut tree.children[look.child_index()],
            event,
            look_layout(layout, look),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let hover = hover_over_bounds(cursor, layout.bounds());
        let stored_hover = tree.state.downcast_mut::<PointerHover>();
        if *stored_hover != hover {
            *stored_hover = hover;
            shell.request_redraw();
        }
        if shell.is_event_captured() {
            return;
        }
        if let (Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), PointerHover::Over) =
            (event, hover)
            && let ButtonPress::Publishes(message) = &self.press
        {
            shell.publish(message.clone());
            shell.capture_event();
        }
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
        let look = self.shown_look(tree);
        self.shown_element(look).as_widget().draw(
            &tree.children[look.child_index()],
            renderer,
            theme,
            style,
            look_layout(layout, look),
            cursor,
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
    ) -> Interaction {
        let look = self.shown_look(tree);
        let look_interaction = self.shown_element(look).as_widget().mouse_interaction(
            &tree.children[look.child_index()],
            look_layout(layout, look),
            cursor,
            viewport,
            renderer,
        );
        match (&self.press, hover_over_bounds(cursor, layout.bounds())) {
            (ButtonPress::Publishes(_), PointerHover::Over) => match look_interaction {
                Interaction::None => Interaction::Pointer,
                child_interaction => child_interaction,
            },
            (ButtonPress::Inert | ButtonPress::Publishes(_), PointerHover::Outside)
            | (ButtonPress::Inert, PointerHover::Over) => look_interaction,
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let look = self.shown_look(tree);
        self.shown_element_mut(look).as_widget_mut().operate(
            &mut tree.children[look.child_index()],
            look_layout(layout, look),
            renderer,
            operation,
        );
    }

    fn overlay<'overlay>(
        &'overlay mut self,
        tree: &'overlay mut Tree,
        layout: Layout<'overlay>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'overlay, Message, Theme, iced::Renderer>> {
        let look = self.shown_look(tree);
        let look_tree = &mut tree.children[look.child_index()];
        self.shown_element_mut(look).as_widget_mut().overlay(
            look_tree,
            look_layout(layout, look),
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'view, Message: Clone + 'view> From<PanelButton<'view, Message>> for Element<'view, Message> {
    fn from(button: PanelButton<'view, Message>) -> Self {
        Element::new(button)
    }
}
