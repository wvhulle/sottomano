use core::{mem::replace, slice};

use iced::{
    Animation, Element, Event, Rectangle, Size, Vector,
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
    animation::Easing,
    mouse::Cursor,
    time::{Duration, Instant},
    touch, window,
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
    duration: Duration,
    on_enter: Message,
    on_exit: Message,
}

pub fn edge_slide<'view, Message: Clone + 'view>(
    content: impl Into<Element<'view, Message>>,
    edge: Position,
    rest: SlidRest,
    on_enter: Message,
    on_exit: Message,
) -> EdgeSlide<'view, Message> {
    EdgeSlide {
        content: content.into(),
        edge,
        edge_gap_px: 0.0,
        rest,
        duration: Duration::ZERO,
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

    #[must_use]
    pub fn duration(self, duration: Duration) -> Self {
        Self { duration, ..self }
    }

    fn extent(&self, size: Size) -> f32 {
        match self.edge {
            Position::Top | Position::Bottom => size.height,
            Position::Left => size.width,
        }
    }

    fn hidden_depth(&self, size: Size) -> f32 {
        match self.rest {
            SlidRest::Full => 0.0,
            SlidRest::Visible { thickness_px } => {
                (self.extent(size) + self.edge_gap_px - thickness_px).max(0.0)
            }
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

enum SlideMotion {
    Unplaced,
    Settled {
        depth: f32,
    },
    AwaitingFrame {
        from_depth: f32,
        to_depth: f32,
    },
    Moving {
        animation: Animation<bool>,
        from_depth: f32,
        to_depth: f32,
        now: Instant,
    },
}

impl SlideMotion {
    fn current_depth(&self) -> f32 {
        match self {
            SlideMotion::Unplaced => 0.0,
            SlideMotion::Settled { depth } => *depth,
            SlideMotion::AwaitingFrame { from_depth, .. } => *from_depth,
            SlideMotion::Moving {
                animation,
                from_depth,
                to_depth,
                now,
            } => animation.interpolate(*from_depth, *to_depth, *now),
        }
    }

    fn heads_elsewhere(&self, target_depth: f32) -> bool {
        let current_target = match self {
            SlideMotion::Unplaced => return true,
            SlideMotion::Settled { depth } => *depth,
            SlideMotion::AwaitingFrame { to_depth, .. } | SlideMotion::Moving { to_depth, .. } => {
                *to_depth
            }
        };
        (current_target - target_depth).abs() > f32::EPSILON
    }
}

struct SlideState {
    motion: SlideMotion,
    pointer: PointerOver,
}

impl<Message: Clone> Widget<Message, iced::Theme, iced::Renderer> for EdgeSlide<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SlideState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(SlideState {
            motion: SlideMotion::Unplaced,
            pointer: PointerOver::Outside,
        })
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
        let target_depth = self.hidden_depth(size);
        let state = tree.state.downcast_mut::<SlideState>();
        if state.motion.heads_elsewhere(target_depth) {
            let from_depth = state.motion.current_depth();
            state.motion = match state.motion {
                SlideMotion::Unplaced => SlideMotion::Settled {
                    depth: target_depth,
                },
                SlideMotion::Settled { .. }
                | SlideMotion::AwaitingFrame { .. }
                | SlideMotion::Moving { .. } => SlideMotion::AwaitingFrame {
                    from_depth,
                    to_depth: target_depth,
                },
            };
        }
        let shift = self.toward_edge(state.motion.current_depth());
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
        let state = tree.state.downcast_mut::<SlideState>();
        if let Event::Window(window::Event::RedrawRequested(frame)) = event {
            state.motion = match replace(&mut state.motion, SlideMotion::Unplaced) {
                SlideMotion::AwaitingFrame {
                    from_depth,
                    to_depth,
                } => SlideMotion::Moving {
                    animation: Animation::new(false)
                        .easing(Easing::EaseOutCubic)
                        .duration(self.duration)
                        .go(true, *frame),
                    from_depth,
                    to_depth,
                    now: *frame,
                },
                SlideMotion::Moving {
                    animation,
                    from_depth,
                    to_depth,
                    ..
                } if animation.is_animating(*frame) => SlideMotion::Moving {
                    animation,
                    from_depth,
                    to_depth,
                    now: *frame,
                },
                SlideMotion::Moving { to_depth, .. } => SlideMotion::Settled { depth: to_depth },
                settled @ (SlideMotion::Unplaced | SlideMotion::Settled { .. }) => settled,
            };
            if let SlideMotion::Moving { .. } = state.motion {
                shell.request_redraw();
                shell.invalidate_layout();
            }
        }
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
        if pointer != state.pointer {
            state.pointer = pointer;
            shell.publish(match pointer {
                PointerOver::Inside => self.on_enter.clone(),
                PointerOver::Outside => self.on_exit.clone(),
            });
        }
        let pointing_event = matches!(event, Event::Mouse(_) | Event::Touch(_));
        if let (SlidRest::Visible { .. }, true) = (self.rest, pointing_event) {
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
        match self.rest {
            SlidRest::Full => self.content.as_widget().mouse_interaction(
                &tree.children[0],
                layout.children().next().unwrap(),
                cursor,
                viewport,
                renderer,
            ),
            SlidRest::Visible { .. } => mouse::Interaction::None,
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
        match self.rest {
            SlidRest::Full => self.content.as_widget_mut().overlay(
                &mut tree.children[0],
                layout.children().next().unwrap(),
                renderer,
                viewport,
                translation,
            ),
            SlidRest::Visible { .. } => None,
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
