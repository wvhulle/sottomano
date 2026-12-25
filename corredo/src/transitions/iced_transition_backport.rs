use std::{
    hash::{DefaultHasher, Hash, Hasher},
    marker::PhantomData,
    slice,
};

use iced::{
    Animation, Element, Event, Length, Rectangle, Size, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        layout::{Limits, Node},
        mouse, overlay, renderer,
        widget::{Operation, Tree, tree},
    },
    animation::Float,
    mouse::Cursor,
    time::Instant,
    widget::space,
    window,
};

pub trait Program: 'static {
    type Value: Copy + 'static;

    fn go(&mut self, value: Self::Value, now: Instant);

    fn is_animating(&self, now: Instant) -> bool;
}

impl<Interpolated> Program for Animation<Interpolated>
where
    Interpolated: Float + Clone + Copy + PartialEq + 'static,
{
    type Value = Interpolated;

    fn go(&mut self, value: Self::Value, now: Instant) {
        self.go_mut(value, now);
    }

    fn is_animating(&self, now: Instant) -> bool {
        Animation::is_animating(self, now)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct TransitionKey(u64);

impl TransitionKey {
    fn hashed(key: impl Hash) -> Self {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        TransitionKey(hasher.finish())
    }
}

enum FinishNotice<Publish> {
    Silent,
    Publishes(Publish),
}

pub struct Transition<'view, Message, ViewedWidget, AnimationProgram, Init, View, Publish>
where
    AnimationProgram: Program,
{
    init: Init,
    view: View,
    on_finish: FinishNotice<Publish>,
    element: Element<'view, Message>,
    key: TransitionKey,
    value: AnimationProgram::Value,
    viewed: PhantomData<fn() -> ViewedWidget>,
}

pub fn transition<'view, Message, ViewedWidget, AnimationProgram, Init, View>(
    value: AnimationProgram::Value,
    init: Init,
    view: View,
) -> Transition<'view, Message, ViewedWidget, AnimationProgram, Init, View, fn() -> Message>
where
    Message: 'view,
    AnimationProgram: Program,
    Init: Fn() -> AnimationProgram + 'view,
    View: Fn(&AnimationProgram, Instant) -> ViewedWidget + 'view,
{
    Transition {
        init,
        view,
        on_finish: FinishNotice::Silent,
        element: Element::new(space::horizontal().width(0.0)),
        key: TransitionKey::default(),
        value,
        viewed: PhantomData,
    }
}

impl<'view, Message, ViewedWidget, AnimationProgram, Init, View, Publish>
    Transition<'view, Message, ViewedWidget, AnimationProgram, Init, View, Publish>
where
    AnimationProgram: Program,
{
    #[must_use]
    pub fn key(self, key: impl Hash) -> Self {
        Self {
            key: TransitionKey::hashed(key),
            ..self
        }
    }

    #[must_use]
    pub fn on_finish(
        self,
        on_finish: Message,
    ) -> Transition<'view, Message, ViewedWidget, AnimationProgram, Init, View, impl Fn() -> Message>
    where
        Message: Clone,
    {
        self.on_finish_with(move || on_finish.clone())
    }

    #[must_use]
    pub fn on_finish_with<NewPublish: Fn() -> Message>(
        self,
        on_finish: NewPublish,
    ) -> Transition<'view, Message, ViewedWidget, AnimationProgram, Init, View, NewPublish> {
        Transition {
            init: self.init,
            view: self.view,
            on_finish: FinishNotice::Publishes(on_finish),
            element: self.element,
            key: self.key,
            value: self.value,
            viewed: PhantomData,
        }
    }
}

struct TransitionState<AnimationProgram> {
    animation: AnimationProgram,
    instant: Instant,
    key: TransitionKey,
}

impl<'view, Message, ViewedWidget, AnimationProgram, Init, View, Publish>
    Widget<Message, iced::Theme, iced::Renderer>
    for Transition<'view, Message, ViewedWidget, AnimationProgram, Init, View, Publish>
where
    ViewedWidget: Into<Element<'view, Message>>,
    AnimationProgram: Program,
    Init: Fn() -> AnimationProgram,
    View: Fn(&AnimationProgram, Instant) -> ViewedWidget,
    Publish: Fn() -> Message,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<TransitionState<AnimationProgram>>()
    }

    fn state(&self) -> tree::State {
        #[expect(
            clippy::disallowed_methods,
            reason = "matches upstream iced's transition, which seeds its clock before the first \
                      frame"
        )]
        let instant = Instant::now();
        tree::State::new(TransitionState {
            animation: (self.init)(),
            instant,
            key: self.key,
        })
    }

    fn children(&self) -> Vec<Tree> {
        Vec::new()
    }

    fn diff(&self, _tree: &mut Tree) {}

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let state = tree
            .state
            .downcast_mut::<TransitionState<AnimationProgram>>();
        if state.key != self.key {
            state.animation = (self.init)();
            state.key = self.key;
        }
        self.element = (self.view)(&state.animation, state.instant).into();
        tree.diff_children(slice::from_ref(&self.element));
        let child = self
            .element
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        Node::with_children(child.size(), vec![child])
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
        self.element.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout.children().next().unwrap(),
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
        self.element.as_widget_mut().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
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
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let state = tree
                .state
                .downcast_mut::<TransitionState<AnimationProgram>>();
            if state.instant != *now {
                let was_animating = state.animation.is_animating(state.instant);
                state.instant = *now;
                state.animation.go(self.value, *now);
                let animating = state.animation.is_animating(*now);
                if animating || was_animating {
                    shell.invalidate_layout();
                }
                if animating {
                    shell.request_redraw();
                }
                if was_animating
                    && !animating
                    && let FinishNotice::Publishes(on_finish) = &self.on_finish
                {
                    shell.publish(on_finish());
                }
            }
        }
        self.element.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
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
        self.element.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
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
        self.element.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'view, Message, ViewedWidget, AnimationProgram, Init, View, Publish>
    From<Transition<'view, Message, ViewedWidget, AnimationProgram, Init, View, Publish>>
    for Element<'view, Message>
where
    Message: 'view,
    ViewedWidget: Into<Element<'view, Message>> + 'view,
    AnimationProgram: Program,
    Init: Fn() -> AnimationProgram + 'view,
    View: Fn(&AnimationProgram, Instant) -> ViewedWidget + 'view,
    Publish: Fn() -> Message + 'view,
{
    fn from(
        transition: Transition<'view, Message, ViewedWidget, AnimationProgram, Init, View, Publish>,
    ) -> Self {
        Element::new(transition)
    }
}
