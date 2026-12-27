mod device_scrolling;
mod kinetic_glide;
mod scroll_builder;
pub(super) mod scroll_motion;
mod scroll_requests;
mod scroller_state;
mod selection_following;

use std::slice::from_ref;

use iced::{
    Element, Event, Length, Point, Rectangle, Size, Vector,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget,
        layout::{Limits, Node},
        mouse, overlay, renderer,
        widget::{Operation, Tree, tree},
    },
    mouse::Cursor,
    time::Duration,
    window,
};
use iced_exwlshell::gesture::GestureReceiver;

use self::{
    device_scrolling::FingerGesture,
    kinetic_glide::{FingerScrollHistory, KineticGlide},
    scroll_motion::ScrollMotion,
    scroll_requests::ScrollRequest,
    scroller_state::{PointerButton, ScrollerState, content_layout},
    selection_following::FollowedSelection,
};
pub use self::{device_scrolling::ScrollAxes, scroll_motion::ScrollPacing};
use crate::{
    orientation::Axis,
    selection_scroll::edge_alpha_fade::{EdgeOverflow, HiddenScrollEdges, ScrollEdgeFade},
    theming::FrameStyle,
    transitions::clip_cursor,
};

const NEGLIGIBLE_SCROLL_PX: f32 = 0.5;
const DEFAULT_FADE_EXTENT_PX: f32 = 20.0;

enum ScrollOwnership<'view, Message> {
    SelfOwned,
    Controlled {
        offset: f32,
        on_scroll: Box<dyn Fn(f32) -> Message + 'view>,
    },
}

pub struct SelectionFollowingScroll<'view, Message, Shown = ()> {
    content: Element<'view, Message>,
    axis: Axis,
    edge_fade: ScrollEdgeFade,
    pacing: ScrollPacing,
    glide_decay: Duration,
    wheel_line_travel_px: f32,
    scroll_axes: ScrollAxes,
    ownership: ScrollOwnership<'view, Message>,
    selection: ScrollSelection,
    shown: Shown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScrollSelection {
    Unselected,
    SelectedAt(usize),
}

pub fn selection_following_scroll<'view, Message: 'view>(
    content: impl Into<Element<'view, Message>>,
    axis: Axis,
    wheel_line_travel_px: f32,
) -> SelectionFollowingScroll<'view, Message> {
    SelectionFollowingScroll {
        content: content.into(),
        axis,
        edge_fade: ScrollEdgeFade::away_from_frame(FrameStyle::default(), DEFAULT_FADE_EXTENT_PX),
        pacing: ScrollPacing::Instant,
        glide_decay: Duration::ZERO,
        wheel_line_travel_px,
        scroll_axes: ScrollAxes::default(),
        ownership: ScrollOwnership::SelfOwned,
        selection: ScrollSelection::Unselected,
        shown: (),
    }
}

impl<'view, Message: 'view, Shown: Clone + PartialEq + 'static>
    From<SelectionFollowingScroll<'view, Message, Shown>> for Element<'view, Message>
{
    fn from(scroller: SelectionFollowingScroll<'view, Message, Shown>) -> Self {
        Self::new(scroller)
    }
}

impl<Message, Shown: Clone + PartialEq + 'static> Widget<Message, iced::Theme, iced::Renderer>
    for SelectionFollowingScroll<'_, Message, Shown>
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ScrollerState<Shown>>()
    }

    fn state(&self) -> tree::State {
        let initial_offset = match &self.ownership {
            ScrollOwnership::SelfOwned => 0.0,
            ScrollOwnership::Controlled { offset, .. } => *offset,
        };
        tree::State::new(ScrollerState {
            scroll_motion: ScrollMotion::resting_at(initial_offset, self.pacing),
            shown: self.shown.clone(),
            followed_selection: FollowedSelection::AwaitingJump,
            pointer_button: PointerButton::Released,
            scroll_request: ScrollRequest::Settled,
            gesture_receiver: GestureReceiver::new(),
            finger_scroll_history: FingerScrollHistory::default(),
            kinetic_glide: KineticGlide::Resting,
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(from_ref(&self.content));
        let state = tree.state.downcast_mut::<ScrollerState<Shown>>();
        state.scroll_motion.apply_pacing(self.pacing);
        if state.shown != self.shown {
            state.shown = self.shown.clone();
            state.scroll_motion.jump_to(0.0);
            state.followed_selection = FollowedSelection::AwaitingJump;
            state.kinetic_glide = KineticGlide::Resting;
        }
        if let ScrollOwnership::Controlled { offset, .. } = &self.ownership {
            state.scroll_motion.set_target(*offset);
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let content_node = self.content.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &self.axis.unbounded_along(limits),
        );
        let natural = content_node.size();
        let visible = self.axis.visible_size(natural, limits.max());
        let max_offset = (self.axis.size_span(natural) - self.axis.size_span(visible)).max(0.0);
        let scroll_motion = &mut tree
            .state
            .downcast_mut::<ScrollerState<Shown>>()
            .scroll_motion;
        scroll_motion.settle_if_instant(max_offset);
        let drawn_offset = scroll_motion.drawn_offset.clamp(0.0, max_offset);
        Node::with_children(
            visible,
            vec![content_node.move_to(Point::ORIGIN - self.axis.along(drawn_offset))],
        )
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
        let bounds = layout.bounds();
        let Some(content_clip) = self
            .axis
            .visible_strip(bounds, viewport)
            .intersection(viewport)
        else {
            return;
        };
        let state = tree.state.downcast_ref::<ScrollerState<Shown>>();
        let hidden_edges = HiddenScrollEdges::clamped_scroll_overflow(
            state.scroll_motion.drawn_offset,
            self.axis.size_span(content_layout(layout).bounds().size()),
            self.axis.size_span(bounds.size()),
        );
        let rows_clip =
            self.edge_fade
                .clear_of_outline(content_clip, *viewport, self.axis, hidden_edges);
        renderer.with_layer(rows_clip, |renderer| {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                content_layout(layout),
                state.content_cursor(self.axis, clip_cursor(cursor, bounds)),
                &rows_clip,
            );
        });
        let faded_area = self.edge_fade.faded_area(bounds, content_clip, self.axis);
        renderer.with_layer(content_clip, |renderer| {
            if hidden_edges.start == EdgeOverflow::Overflowing {
                self.edge_fade
                    .draw_on(self.axis.start_edge(), renderer, theme, faded_area);
            }
            if hidden_edges.end == EdgeOverflow::Overflowing {
                self.edge_fade
                    .draw_on(self.axis.end_edge(), renderer, theme, faded_area);
            }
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
        let bounds = layout.bounds();
        {
            let state = tree.state.downcast_mut::<ScrollerState<Shown>>();
            match event {
                Event::Window(window::Event::RedrawRequested(now)) => {
                    self.receive_scroll_gestures(state, *now);
                    self.advance_kinetic_glide(state, layout, *now, shell);
                    self.fulfil_scroll_request(state, layout, shell);
                    self.advance_scroll(state, layout, cursor, *now, shell);
                }
                Event::Mouse(mouse::Event::WheelScrolled { delta })
                    if state.finger_gesture() == FingerGesture::Owned
                        && cursor.position_over(bounds).is_some() =>
                {
                    self.scroll_by_device(state, layout, *delta, shell);
                    return;
                }
                Event::Mouse(mouse::Event::ButtonPressed(_)) => {
                    state.pointer_button = PointerButton::Held;
                    state.kinetic_glide = KineticGlide::Resting;
                }
                _ => {}
            }
        }
        let content_cursor = tree
            .state
            .downcast_ref::<ScrollerState<Shown>>()
            .content_cursor(self.axis, clip_cursor(cursor, bounds));
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            content_layout(layout),
            content_cursor,
            renderer,
            clipboard,
            shell,
            &self.axis.visible_strip(bounds, viewport),
        );
        let state = tree.state.downcast_mut::<ScrollerState<Shown>>();
        match event {
            Event::Window(window::Event::RedrawRequested(_)) => {
                self.keep_selection_clear_of_fades(state, layout, shell);
            }
            Event::Mouse(mouse::Event::ButtonReleased(_)) => {
                state.pointer_button = PointerButton::Released;
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta })
                if !shell.is_event_captured() && cursor.position_over(bounds).is_some() =>
            {
                self.scroll_by_device(state, layout, *delta, shell);
            }
            _ => {}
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
        let bounds = layout.bounds();
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            content_layout(layout),
            tree.state
                .downcast_ref::<ScrollerState<Shown>>()
                .content_cursor(self.axis, clip_cursor(cursor, bounds)),
            &self.axis.visible_strip(bounds, viewport),
            renderer,
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<ScrollerState<Shown>>();
        operation.scrollable(
            None,
            layout.bounds(),
            content_layout(layout).bounds(),
            Vector::ZERO,
            state,
        );
        operation.custom(None, layout.bounds(), &mut state.gesture_receiver);
        operation.traverse(&mut |operation| {
            self.content.as_widget_mut().operate(
                &mut tree.children[0],
                content_layout(layout),
                renderer,
                operation,
            );
        });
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
            content_layout(layout),
            renderer,
            viewport,
            translation,
        )
    }
}
