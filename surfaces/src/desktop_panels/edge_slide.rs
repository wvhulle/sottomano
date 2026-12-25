use core::slice;

use iced::{
    Element, Event, Rectangle, Size, Vector,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget,
        layout::{Limits, Node},
        mouse, overlay, renderer,
        widget::{
            Operation, Tree,
            operation::{
                Scrollable,
                scrollable::{AbsoluteOffset, RelativeOffset},
            },
            tree,
        },
    },
    mouse::Cursor,
    touch,
};
use sottomano_toml_config::screen_edges::Position;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SlidRest {
    Full,
    Visible { thickness_px: f32 },
}

pub struct EdgeSlide<'view, Message> {
    content: Element<'view, Message>,
    edge: Position,
    edge_gap_px: f32,
    rest: SlidRest,
    reveal_fraction: f32,
    on_enter: Message,
    on_exit: Message,
}

pub fn edge_slide<'view, Message: Clone + 'view>(
    content: impl Into<Element<'view, Message>>,
    edge: Position,
    rest: SlidRest,
    reveal_fraction: f32,
    on_enter: Message,
    on_exit: Message,
) -> EdgeSlide<'view, Message> {
    EdgeSlide {
        content: content.into(),
        edge,
        edge_gap_px: 0.0,
        rest,
        reveal_fraction,
        on_enter,
        on_exit,
    }
}

impl<Message> EdgeSlide<'_, Message> {
    #[must_use]
    pub fn edge_gap(self, edge_gap_px: f32) -> Self {
        Self {
            edge_gap_px,
            ..self
        }
    }

    fn extent(&self, size: Size) -> f32 {
        match self.edge {
            Position::Top | Position::Bottom => size.height,
            Position::Left => size.width,
        }
    }

    fn slid_depth(&self, size: Size) -> f32 {
        match self.rest {
            SlidRest::Full => 0.0,
            SlidRest::Visible { thickness_px } => {
                (self.extent(size) + self.edge_gap_px - thickness_px).max(0.0)
                    * (1.0 - self.reveal_fraction)
            }
        }
    }

    fn concealment(&self) -> Concealment {
        match self.rest {
            SlidRest::Visible { .. } if self.reveal_fraction < 1.0 => Concealment::Concealed,
            SlidRest::Full | SlidRest::Visible { .. } => Concealment::Revealed,
        }
    }

    fn toward_edge(&self, depth: f32) -> Vector {
        match self.edge {
            Position::Top => Vector::new(0.0, -depth),
            Position::Bottom => Vector::new(0.0, depth),
            Position::Left => Vector::new(-depth, 0.0),
        }
    }

    fn visible_bounds(&self, own: Rectangle, slid: Rectangle) -> Rectangle {
        let gap = self.edge_gap_px;
        let screen_side = match self.edge {
            Position::Top => Rectangle {
                y: own.y - gap,
                height: own.height + gap,
                ..own
            },
            Position::Bottom => Rectangle {
                height: own.height + gap,
                ..own
            },
            Position::Left => Rectangle {
                x: own.x - gap,
                width: own.width + gap,
                ..own
            },
        };
        slid.intersection(&screen_side).unwrap_or(Rectangle {
            width: 0.0,
            height: 0.0,
            ..slid
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PointerOver {
    Inside,
    Outside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Concealment {
    Concealed,
    Revealed,
}

impl<Message: Clone> Widget<Message, iced::Theme, iced::Renderer> for EdgeSlide<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<PointerOver>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(PointerOver::Outside)
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<iced::Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let child = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let size = child.size();
        let shift = self.toward_edge(self.slid_depth(size));
        Node::with_children(size, vec![child.translate(shift)])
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
        let child_layout = layout.children().next().unwrap();
        let visible = self.visible_bounds(layout.bounds(), child_layout.bounds());
        renderer.with_layer(visible, |renderer| {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
        });
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let child_layout = layout.children().next().unwrap();
        let visible = self.visible_bounds(layout.bounds(), child_layout.bounds());
        let content = &mut self.content;
        let child_tree = &mut tree.children[0];
        operation.scrollable(None, visible, visible, Vector::ZERO, &mut StillScroll);
        operation.traverse(&mut |operation| {
            content
                .as_widget_mut()
                .operate(child_tree, child_layout, renderer, operation);
        });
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
        let child_layout = layout.children().next().unwrap();
        let visible = self.visible_bounds(layout.bounds(), child_layout.bounds());
        let pointer_before = tree.state.downcast_mut::<PointerOver>();
        let pointer_at = |position| {
            if visible.contains(position) {
                PointerOver::Inside
            } else {
                PointerOver::Outside
            }
        };
        let pointer = match event {
            Event::Mouse(mouse::Event::CursorLeft) => PointerOver::Outside,
            Event::Touch(touch::Event::FingerPressed { position, .. }) => pointer_at(*position),
            _ => cursor.position().map_or(PointerOver::Outside, pointer_at),
        };
        if pointer != *pointer_before {
            *pointer_before = pointer;
            shell.publish(match pointer {
                PointerOver::Inside => self.on_enter.clone(),
                PointerOver::Outside => self.on_exit.clone(),
            });
        }
        let pointing_event = matches!(event, Event::Mouse(_) | Event::Touch(_));
        if let (Concealment::Concealed, true) = (self.concealment(), pointing_event) {
            if pointer == PointerOver::Inside {
                shell.capture_event();
            }
            return;
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            child_layout,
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
        match self.concealment() {
            Concealment::Revealed => self.content.as_widget().mouse_interaction(
                &tree.children[0],
                layout.children().next().unwrap(),
                cursor,
                viewport,
                renderer,
            ),
            Concealment::Concealed => mouse::Interaction::None,
        }
    }

    fn overlay<'tree>(
        &'tree mut self,
        tree: &'tree mut Tree,
        layout: Layout<'tree>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'tree, Message, iced::Theme, iced::Renderer>> {
        match self.concealment() {
            Concealment::Revealed => self.content.as_widget_mut().overlay(
                &mut tree.children[0],
                layout.children().next().unwrap(),
                renderer,
                viewport,
                translation,
            ),
            Concealment::Concealed => None,
        }
    }
}

struct StillScroll;

impl Scrollable for StillScroll {
    fn snap_to(&mut self, _offset: RelativeOffset<Option<f32>>) {}

    fn scroll_to(&mut self, _offset: AbsoluteOffset<Option<f32>>) {}

    fn scroll_by(
        &mut self,
        _offset: AbsoluteOffset,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
    ) {
    }
}

impl<'view, Message: Clone + 'view> From<EdgeSlide<'view, Message>> for Element<'view, Message> {
    fn from(edge_slide: EdgeSlide<'view, Message>) -> Self {
        Element::new(edge_slide)
    }
}
