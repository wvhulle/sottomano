use corredo::transitions::fade_toward_color;
use iced::{
    Color, Element, Event, Length, Rectangle, Shadow, Size, Vector,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget,
        layout::{Limits, Node},
        mouse, overlay, renderer,
        widget::{Operation, Tree, tree},
    },
    mouse::Cursor,
    widget::container,
};

use crate::notification_toasts::typing_under_cards::CardBackgroundFade;

pub struct ToastCardBackdrop<'view, Message> {
    content: Element<'view, Message>,
    resting_style: container::Style,
    pointed_style: container::Style,
    background_fade: CardBackgroundFade,
}

impl<'view, Message> ToastCardBackdrop<'view, Message> {
    pub fn new(
        content: impl Into<Element<'view, Message>>,
        resting_style: container::Style,
        pointed_style: container::Style,
        background_fade: CardBackgroundFade,
    ) -> Self {
        Self {
            content: content.into(),
            resting_style,
            pointed_style,
            background_fade,
        }
    }
}

fn faded_shadow_style(resting_style: &container::Style, fade_level: f32) -> container::Style {
    let remaining = 1.0 - fade_level;
    container::Style {
        shadow: Shadow {
            color: resting_style.shadow.color.scale_alpha(remaining),
            ..resting_style.shadow
        },
        ..*resting_style
    }
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for ToastCardBackdrop<'_, Message> {
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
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
        let card_bounds = layout.bounds();
        let fade_level = self.background_fade.fade_level_over(card_bounds);
        let control_interaction = self
            .content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer);
        let shown_style = match control_interaction {
            mouse::Interaction::None | mouse::Interaction::Idle if cursor.is_over(card_bounds) => {
                &self.pointed_style
            }
            _ => &self.resting_style,
        };
        container::draw_background(
            renderer,
            &faded_shadow_style(shown_style, fade_level),
            card_bounds,
        );
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
        renderer.with_layer(card_bounds, |renderer| {
            fade_toward_color(Color::TRANSPARENT, fade_level, renderer, card_bounds);
        });
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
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
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn overlay<'tree>(
        &'tree mut self,
        tree: &'tree mut Tree,
        layout: Layout<'tree>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'tree, Message, iced::Theme, iced::Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
    }
}

impl<'view, Message: 'view> From<ToastCardBackdrop<'view, Message>> for Element<'view, Message> {
    fn from(backdrop: ToastCardBackdrop<'view, Message>) -> Self {
        Element::new(backdrop)
    }
}

#[cfg(test)]
mod tests {
    use iced::{Color, Shadow, border, widget::container};

    use super::faded_shadow_style;

    #[test]
    fn fading_scales_the_shadow_and_leaves_the_card_to_the_uniform_fade() {
        let resting_style = container::Style::default()
            .background(Color::WHITE)
            .border(border::rounded(4.0).color(Color::WHITE).width(1.0))
            .shadow(Shadow {
                color: Color::BLACK,
                ..Shadow::default()
            });
        let faded = faded_shadow_style(&resting_style, 0.75);
        assert_eq!(faded.background, resting_style.background);
        assert!((faded.shadow.color.a - 0.25).abs() <= 0.001);
        assert_eq!(faded.border, resting_style.border);
    }
}
