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

pub fn center_pinned_row<'view, Message>(
    start: impl Into<Element<'view, Message>>,
    center: impl Into<Element<'view, Message>>,
    end: impl Into<Element<'view, Message>>,
) -> CenterPinnedRow<'view, Message> {
    CenterPinnedRow {
        zones: [start.into(), center.into(), end.into()],
        spacing: 0.0,
    }
}

pub struct CenterPinnedRow<'view, Message> {
    zones: [Element<'view, Message>; 3],
    spacing: f32,
}

impl<'view, Message: 'view> From<CenterPinnedRow<'view, Message>> for Element<'view, Message> {
    fn from(pinned_row: CenterPinnedRow<'view, Message>) -> Self {
        Element::new(pinned_row)
    }
}

impl<Message> CenterPinnedRow<'_, Message> {
    #[must_use]
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }
}

fn zone_node_within<Message>(
    zone: &mut Element<'_, Message>,
    zone_tree: &mut Tree,
    renderer: &iced::Renderer,
    room_width: f32,
    row_height: f32,
) -> Node {
    zone.as_widget_mut().layout(
        zone_tree,
        renderer,
        &Limits::new(Size::ZERO, Size::new(room_width.max(0.0), row_height)),
    )
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for CenterPinnedRow<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.zones.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.zones);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let row_size = limits.resolve(Length::Fill, Length::Fill, Size::ZERO);
        let [start, center, end] = &mut self.zones;
        let [start_tree, center_tree, end_tree] =
            <&mut [Tree; 3]>::try_from(tree.children.as_mut_slice())
                .expect("diff keeps one tree per zone");
        let start_node =
            zone_node_within(start, start_tree, renderer, row_size.width, row_size.height);
        let start_width = start_node.size().width;
        let end_node = zone_node_within(
            end,
            end_tree,
            renderer,
            row_size.width - start_width - self.spacing,
            row_size.height,
        );
        let end_width = end_node.size().width;
        let center_node = zone_node_within(
            center,
            center_tree,
            renderer,
            row_size.width - start_width - end_width - 2.0 * self.spacing,
            row_size.height,
        );
        let center_width = center_node.size().width;
        let center_left = ((row_size.width - center_width) / 2.0)
            .min(row_size.width - end_width - self.spacing - center_width)
            .max(start_width + self.spacing);
        let vertically_centered = |node: Node, left: f32| {
            let top = (row_size.height - node.size().height) / 2.0;
            node.move_to((left, top))
        };
        Node::with_children(
            row_size,
            vec![
                vertically_centered(start_node, 0.0),
                vertically_centered(center_node, center_left),
                vertically_centered(end_node, row_size.width - end_width),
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
        self.zones
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .for_each(|((zone, zone_tree), zone_layout)| {
                zone.as_widget_mut().update(
                    zone_tree,
                    event,
                    zone_layout,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            });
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
        self.zones
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .for_each(|((zone, zone_tree), zone_layout)| {
                zone.as_widget().draw(
                    zone_tree,
                    renderer,
                    theme,
                    style,
                    zone_layout,
                    cursor,
                    viewport,
                );
            });
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> Interaction {
        self.zones
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((zone, zone_tree), zone_layout)| {
                zone.as_widget().mouse_interaction(
                    zone_tree,
                    zone_layout,
                    cursor,
                    viewport,
                    renderer,
                )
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
            self.zones
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .for_each(|((zone, zone_tree), zone_layout)| {
                    zone.as_widget_mut()
                        .operate(zone_tree, zone_layout, renderer, operation);
                });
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
            &mut self.zones,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}
