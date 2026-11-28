use core::slice;

use corredo::theming::{FrameStyle, OutlineTracing, OutlinedSides};
use iced::{
    Border, Color, Element, Event, Length, Padding, Rectangle, Size, Vector,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget,
        layout::{Limits, Node},
        mouse, overlay, renderer,
        widget::{Operation, Tree},
    },
    alignment::Vertical,
    border::Radius,
    mouse::Cursor,
    widget::container,
};
use iced_exwlshell::BlurRegions;
use sottomano_toml_config::screen_edges::Position;

use crate::desktop_panels::region_reporter::{BackdropBlur, PointerInput, RegionRoles};

#[must_use]
pub fn inward_outlined_sides(panel_position: Position) -> OutlinedSides {
    let traced_unless_against = |screen_side: Position| {
        if panel_position == screen_side {
            OutlineTracing::Omitted
        } else {
            OutlineTracing::Drawn
        }
    };
    OutlinedSides {
        top: traced_unless_against(Position::Top),
        right: OutlineTracing::Drawn,
        bottom: traced_unless_against(Position::Bottom),
        left: traced_unless_against(Position::Left),
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PanelGroupFrame {
    pub frame: FrameStyle,
    pub outlined_sides: OutlinedSides,
    pub backdrop_blur: BackdropBlur,
    pub height_px: f32,
    pub horizontal_padding_px: f32,
}

#[derive(Debug, Clone, Copy)]
pub enum PanelGroupFrames {
    SharedStrip,
    SeparatePills(PanelGroupFrame),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusedGroup {
    At(usize),
    Absent,
}

pub struct PanelGroupViews<'view, Message> {
    pub groups: Vec<Element<'view, Message>>,
    pub focused_group: FocusedGroup,
}

impl<'view, Message> From<Vec<Element<'view, Message>>> for PanelGroupViews<'view, Message> {
    fn from(groups: Vec<Element<'view, Message>>) -> Self {
        Self {
            groups,
            focused_group: FocusedGroup::Absent,
        }
    }
}

impl<'view, Message: 'view> PanelGroupViews<'view, Message> {
    #[must_use]
    pub fn map<Mapped: 'view>(
        self,
        mapping: impl Fn(Message) -> Mapped + Clone + 'view,
    ) -> PanelGroupViews<'view, Mapped> {
        PanelGroupViews {
            groups: self
                .groups
                .into_iter()
                .map(|group| group.map(mapping.clone()))
                .collect(),
            focused_group: self.focused_group,
        }
    }
}

impl<'view, Message> FromIterator<PanelGroupViews<'view, Message>>
    for PanelGroupViews<'view, Message>
{
    fn from_iter<Views: IntoIterator<Item = PanelGroupViews<'view, Message>>>(
        group_views: Views,
    ) -> Self {
        group_views.into_iter().fold(
            Self {
                groups: Vec::new(),
                focused_group: FocusedGroup::Absent,
            },
            |mut combined, appended| {
                let offset = combined.groups.len();
                combined.focused_group = match (combined.focused_group, appended.focused_group) {
                    (FocusedGroup::At(position), _) => FocusedGroup::At(position),
                    (FocusedGroup::Absent, FocusedGroup::At(position)) => {
                        FocusedGroup::At(offset + position)
                    }
                    (FocusedGroup::Absent, FocusedGroup::Absent) => FocusedGroup::Absent,
                };
                combined.groups.extend(appended.groups);
                combined
            },
        )
    }
}

pub fn framed_panel_group<'view, Message: 'view>(
    content: impl Into<Element<'view, Message>>,
    group_frame: &PanelGroupFrame,
) -> Element<'view, Message> {
    panel_frame(
        container(content)
            .height(Length::Fixed(group_frame.height_px))
            .align_y(Vertical::Center)
            .padding([0.0, group_frame.horizontal_padding_px]),
        group_frame.frame,
    )
    .outlined_sides(group_frame.outlined_sides)
    .backdrop_blur(group_frame.backdrop_blur)
    .into()
}

pub fn panel_frame<'view, Message>(
    content: impl Into<Element<'view, Message>>,
    frame: FrameStyle,
) -> PanelFrame<'view, Message> {
    PanelFrame {
        content: content.into(),
        frame,
        outlined_sides: OutlinedSides::ALL,
        backdrop_blur: BackdropBlur::Clear,
    }
}

pub struct PanelFrame<'view, Message> {
    content: Element<'view, Message>,
    frame: FrameStyle,
    outlined_sides: OutlinedSides,
    backdrop_blur: BackdropBlur,
}

impl<Message> PanelFrame<'_, Message> {
    #[must_use]
    pub fn outlined_sides(mut self, sides: OutlinedSides) -> Self {
        self.outlined_sides = sides;
        self
    }

    #[must_use]
    pub fn backdrop_blur(mut self, backdrop_blur: BackdropBlur) -> Self {
        self.backdrop_blur = backdrop_blur;
        self
    }

    fn outline_clearance(&self) -> Padding {
        let outline_width = self.frame.outline_width();
        let cleared = |side_tracing: OutlineTracing| match side_tracing {
            OutlineTracing::Drawn => outline_width,
            OutlineTracing::Omitted => 0.0,
        };
        Padding {
            top: cleared(self.outlined_sides.top),
            right: cleared(self.outlined_sides.right),
            bottom: cleared(self.outlined_sides.bottom),
            left: cleared(self.outlined_sides.left),
        }
    }

    fn drawn_radius(&self) -> Radius {
        self.frame.drawn_corners(self.outlined_sides)
    }

    fn blur_regions(&self, bounds: Rectangle) -> BlurRegions {
        RegionRoles {
            pointer_input: PointerInput::default(),
            backdrop_blur: self.backdrop_blur,
            corner_radius: self.drawn_radius(),
        }
        .blur_rows(&[bounds])
    }

    fn draw_fill(
        renderer: &mut iced::Renderer,
        frame_style: &container::Style,
        bounds: Rectangle,
        radius: Radius,
    ) {
        let fill_without_outline = container::Style {
            border: Border {
                width: 0.0,
                radius,
                ..frame_style.border
            },
            ..*frame_style
        };
        container::draw_background(renderer, &fill_without_outline, bounds);
    }

    fn draw_outline(
        &self,
        renderer: &mut iced::Renderer,
        outline: Border,
        bounds: Rectangle,
        viewport: &Rectangle,
        radius: Radius,
    ) {
        if outline.width <= 0.0 {
            return;
        }
        let Some(visible_bounds) = bounds.intersection(viewport) else {
            return;
        };
        renderer.with_layer(visible_bounds, |renderer| {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: self
                        .outlined_sides
                        .push_unoutlined_past(bounds, outline.width),
                    border: Border { radius, ..outline },
                    ..renderer::Quad::default()
                },
                Color::TRANSPARENT,
            );
        });
    }
}

impl<'view, Message: 'view> From<PanelFrame<'view, Message>> for Element<'view, Message> {
    fn from(frame: PanelFrame<'view, Message>) -> Self {
        let content_size = frame.content.as_widget().size();
        let outline_clearance = frame.outline_clearance();
        let content_inside_outline = container(frame.content)
            .width(content_size.width)
            .height(content_size.height)
            .padding(outline_clearance);
        Self::new(PanelFrame {
            content: content_inside_outline.into(),
            ..frame
        })
    }
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for PanelFrame<'_, Message> {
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
        let bounds = layout.bounds();
        let radius = self.drawn_radius();
        let resolved_frame = self.frame.container_style(theme);
        Self::draw_fill(renderer, &resolved_frame, bounds, radius);
        let framed_style = renderer::Style {
            text_color: resolved_frame.text_color.unwrap_or(style.text_color),
        };
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            &framed_style,
            layout,
            cursor,
            viewport,
        );
        self.draw_outline(renderer, resolved_frame.border, bounds, viewport, radius);
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let bounds = layout.bounds();
        operation.custom(None, bounds, &mut self.blur_regions(bounds));
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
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
    use iced::{Padding, Rectangle, widget::space};
    use sottomano_toml_config::screen_edges::Position;

    use super::{FrameStyle, inward_outlined_sides, panel_frame};
    use crate::desktop_panels::region_reporter::BackdropBlur;

    #[test]
    fn a_top_panel_blurs_its_screen_edge_corners_square() {
        let frame = panel_frame::<()>(space(), FrameStyle::default().with_corner_radius(8.0))
            .outlined_sides(inward_outlined_sides(Position::Top))
            .backdrop_blur(BackdropBlur::Blurred);
        let pill = Rectangle {
            x: 10.0,
            y: 0.0,
            width: 60.0,
            height: 24.0,
        };
        let rows = frame.blur_regions(pill).0;
        let top_row = rows.iter().find(|row| row.y == 0).expect("top row");
        let bottom_row = rows.iter().find(|row| row.y == 23).expect("bottom row");
        assert_eq!((top_row.x, top_row.width), (10, 60));
        assert!(bottom_row.x > 10 && bottom_row.width < 60);
    }

    #[test]
    fn a_bottom_panel_clears_the_outline_on_every_side_but_the_screen_edge() {
        let frame_style = FrameStyle::default();
        let outline_width = frame_style.outline_width();
        let frame = panel_frame::<()>(space(), frame_style)
            .outlined_sides(inward_outlined_sides(Position::Bottom));
        assert_eq!(
            frame.outline_clearance(),
            Padding {
                top: outline_width,
                right: outline_width,
                bottom: 0.0,
                left: outline_width,
            }
        );
    }
}
