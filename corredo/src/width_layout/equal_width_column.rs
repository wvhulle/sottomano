use iced::{
    Element, Event, Length, Rectangle, Size, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        layout::{Limits, Node},
        overlay, renderer,
        widget::{Operation, Tree},
    },
    mouse::{Cursor, Interaction},
};

pub fn equal_width_column<'view, Message>(
    rows: impl IntoIterator<Item = impl Into<Element<'view, Message>>>,
) -> EqualWidthColumn<'view, Message> {
    EqualWidthColumn {
        rows: rows.into_iter().map(Into::into).collect(),
        spacing: 0.0,
        width: Length::Shrink,
    }
}

pub struct EqualWidthColumn<'view, Message> {
    rows: Vec<Element<'view, Message>>,
    spacing: f32,
    width: Length,
}

impl<'view, Message: 'view> From<EqualWidthColumn<'view, Message>> for Element<'view, Message> {
    fn from(column: EqualWidthColumn<'view, Message>) -> Self {
        Element::new(column)
    }
}

impl<Message> EqualWidthColumn<'_, Message> {
    #[must_use]
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    fn widest_intrinsic_width(
        &mut self,
        trees: &mut [Tree],
        renderer: &iced::Renderer,
        limits: &Limits,
    ) -> f32 {
        let intrinsic = Limits::with_compression(
            Size::ZERO,
            limits.max(),
            Size::new(true, limits.compression().height),
        );
        self.rows
            .iter_mut()
            .zip(trees)
            .map(|(row, tree)| {
                row.as_widget_mut()
                    .layout(tree, renderer, &intrinsic)
                    .size()
                    .width
            })
            .fold(limits.min().width, f32::max)
    }
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for EqualWidthColumn<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.rows.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.rows);
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let intrinsic_width = self
            .widest_intrinsic_width(&mut tree.children, renderer, limits)
            .ceil();
        let width = limits
            .resolve(self.width, Length::Shrink, Size::new(intrinsic_width, 0.0))
            .width;
        let stretched = Limits::new(Size::new(width, 0.0), Size::new(width, limits.max().height));
        let mut top = 0.0;
        let nodes = self
            .rows
            .iter_mut()
            .zip(&mut tree.children)
            .map(|(row, tree)| {
                let node = row
                    .as_widget_mut()
                    .layout(tree, renderer, &stretched)
                    .move_to((0.0, top));
                top += node.size().height + self.spacing;
                node
            })
            .collect();
        let height = (top - self.spacing).max(0.0);
        Node::with_children(Size::new(width, height), nodes)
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
        for ((row, tree), layout) in self
            .rows
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            row.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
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
        for ((row, tree), layout) in self.rows.iter().zip(&tree.children).zip(layout.children()) {
            row.as_widget()
                .draw(tree, renderer, theme, style, layout, cursor, viewport);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> Interaction {
        self.rows
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((row, tree), layout)| {
                row.as_widget()
                    .mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            for ((row, tree), layout) in self
                .rows
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                row.as_widget_mut()
                    .operate(tree, layout, renderer, operation);
            }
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
        overlay::from_children(
            &mut self.rows,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}
