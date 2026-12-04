mod popup_trigger_overlay;

use iced::{
    Element, Event, Length, Rectangle, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        layout::{Limits, Node},
        mouse, overlay, renderer,
        widget::{Operation, Tree},
    },
    mouse::Cursor,
    time::Duration,
    widget::container,
};

use self::popup_trigger_overlay::PopupOverlay;
use crate::{
    orientation::Edge,
    popovers::{AnchoredPopup, anchored_popup},
    theming::FrameStyle,
};

const TRIGGER_CHILD: usize = 0;
const POPUP_CHILD: usize = 1;
const DEFAULT_CONTENT_PADDING_PX: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PopupVisibility {
    Open,
    #[default]
    Closed,
}

pub struct PopupTrigger<'view, Message> {
    trigger: Element<'view, Message>,
    popup: AnchoredPopup<'view, Message>,
    visibility: PopupVisibility,
}

pub fn popup_trigger<'view, Message: Clone + 'view>(
    trigger: impl Into<Element<'view, Message>>,
    content: impl Into<Element<'view, Message>>,
    visibility: PopupVisibility,
) -> PopupTrigger<'view, Message> {
    PopupTrigger {
        trigger: trigger.into(),
        popup: anchored_popup(
            container(content).padding(DEFAULT_CONTENT_PADDING_PX),
            Rectangle::default(),
        ),
        visibility,
    }
}

impl<'view, Message: Clone + 'view> PopupTrigger<'view, Message> {
    #[must_use]
    pub fn side(self, side: Edge) -> Self {
        Self {
            popup: self.popup.side(side),
            ..self
        }
    }

    #[must_use]
    pub fn gap(self, gap_px: f32) -> Self {
        Self {
            popup: self.popup.gap(gap_px),
            ..self
        }
    }

    #[must_use]
    pub fn frame(self, frame: FrameStyle, outline_width: f32) -> Self {
        Self {
            popup: self.popup.frame(frame, outline_width),
            ..self
        }
    }

    #[must_use]
    pub fn morph_duration(self, morph_duration: Duration) -> Self {
        Self {
            popup: self.popup.morph_duration(morph_duration),
            ..self
        }
    }

    #[must_use]
    pub fn on_dismiss(self, dismissal: Message) -> Self {
        Self {
            popup: self.popup.dismissed_by(dismissal),
            ..self
        }
    }
}

impl<'view, Message: Clone + 'view> From<PopupTrigger<'view, Message>> for Element<'view, Message> {
    fn from(trigger: PopupTrigger<'view, Message>) -> Self {
        Element::new(trigger)
    }
}

impl<'view, Message: Clone + 'view> Widget<Message, Theme, iced::Renderer>
    for PopupTrigger<'view, Message>
{
    fn children(&self) -> Vec<Tree> {
        vec![
            Tree::new(&self.trigger),
            Tree::new(&self.popup as &dyn Widget<Message, Theme, iced::Renderer>),
        ]
    }

    fn diff(&self, tree: &mut Tree) {
        if tree.children.len() <= POPUP_CHILD {
            tree.children = Widget::<Message, Theme, iced::Renderer>::children(self);
            return;
        }
        tree.children[TRIGGER_CHILD].diff(&self.trigger);
        let popup: &dyn Widget<Message, Theme, iced::Renderer> = &self.popup;
        if self.visibility == PopupVisibility::Open {
            tree.children[POPUP_CHILD].diff(popup);
        } else {
            tree.children[POPUP_CHILD] = Tree::new(popup);
        }
    }

    fn size(&self) -> Size<Length> {
        self.trigger.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        self.trigger
            .as_widget_mut()
            .layout(&mut tree.children[TRIGGER_CHILD], renderer, limits)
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
        self.trigger.as_widget().draw(
            &tree.children[TRIGGER_CHILD],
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
        self.trigger.as_widget_mut().operate(
            &mut tree.children[TRIGGER_CHILD],
            layout,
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
        self.trigger.as_widget_mut().update(
            &mut tree.children[TRIGGER_CHILD],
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
        self.trigger.as_widget().mouse_interaction(
            &tree.children[TRIGGER_CHILD],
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
    ) -> Option<overlay::Element<'tree, Message, Theme, iced::Renderer>> {
        let (trigger_tree, popup_tree) = tree.children.split_at_mut(POPUP_CHILD);
        if self.visibility == PopupVisibility::Closed {
            return self.trigger.as_widget_mut().overlay(
                &mut trigger_tree[TRIGGER_CHILD],
                layout,
                renderer,
                viewport,
                translation,
            );
        }
        self.popup.set_anchor(layout.bounds() + translation);
        Some(overlay::Element::new(Box::new(PopupOverlay {
            popup: &mut self.popup,
            tree: &mut popup_tree[0],
        })))
    }
}
