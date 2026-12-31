use iced::{
    Element, Event, Length, Rectangle, Size,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        layout::{Limits, Node},
        renderer,
        widget::{Operation, Tree},
    },
    mouse::{Cursor, Interaction},
};

pub fn equal_width_grid<'view, Message>(
    cells: impl IntoIterator<Item = impl Into<Element<'view, Message>>>,
) -> EqualWidthGrid<'view, Message> {
    EqualWidthGrid {
        cells: cells.into_iter().map(Into::into).collect(),
        spacing: 0.0,
    }
}

pub struct EqualWidthGrid<'view, Message> {
    cells: Vec<Element<'view, Message>>,
    spacing: f32,
}

impl<Message> EqualWidthGrid<'_, Message> {
    #[must_use]
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }
}

impl<'view, Message: 'view> From<EqualWidthGrid<'view, Message>> for Element<'view, Message> {
    fn from(grid: EqualWidthGrid<'view, Message>) -> Self {
        Element::new(grid)
    }
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn balanced_column_count(
    cell_count: usize,
    widest_cell: f32,
    spacing: f32,
    available_width: f32,
) -> usize {
    let fitting_columns = ((available_width + spacing) / (widest_cell + spacing).max(1.0)) as usize;
    let row_count = cell_count.div_ceil(fitting_columns.max(1)).max(1);
    cell_count.div_ceil(row_count).max(1)
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for EqualWidthGrid<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.cells.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.cells);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    #[allow(clippy::cast_precision_loss)]
    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let available = limits.max();
        let intrinsic = Limits::with_compression(Size::ZERO, available, Size::new(true, true));
        let widest_cell = self
            .cells
            .iter_mut()
            .zip(&mut tree.children)
            .map(|(cell, state)| {
                cell.as_widget_mut()
                    .layout(state, renderer, &intrinsic)
                    .size()
                    .width
            })
            .fold(0.0, f32::max)
            .ceil();
        let column_count =
            balanced_column_count(self.cells.len(), widest_cell, self.spacing, available.width);
        let mut cells = self.cells.iter_mut().zip(&mut tree.children);
        let mut nodes = Vec::with_capacity(cells.len());
        let mut top = 0.0;
        while cells.len() > 0 {
            let row_length = cells.len().min(column_count);
            let cell_width =
                (available.width - self.spacing * (row_length - 1) as f32) / row_length as f32;
            let cell_limits = Limits::new(
                Size::new(cell_width, 0.0),
                Size::new(cell_width, available.height),
            );
            let mut row_height = 0.0_f32;
            for (column, (cell, state)) in cells.by_ref().take(row_length).enumerate() {
                let node = cell
                    .as_widget_mut()
                    .layout(state, renderer, &cell_limits)
                    .move_to((column as f32 * (cell_width + self.spacing), top));
                row_height = row_height.max(node.size().height);
                nodes.push(node);
            }
            top += row_height + self.spacing;
        }
        let height = (top - self.spacing).max(0.0);
        Node::with_children(Size::new(available.width, height), nodes)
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
        for ((cell, state), bounds) in self
            .cells
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            cell.as_widget_mut().update(
                state, event, bounds, cursor, renderer, clipboard, shell, viewport,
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
        for ((cell, state), bounds) in self.cells.iter().zip(&tree.children).zip(layout.children())
        {
            cell.as_widget()
                .draw(state, renderer, theme, style, bounds, cursor, viewport);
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
        self.cells
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((cell, state), bounds)| {
                cell.as_widget()
                    .mouse_interaction(state, bounds, cursor, viewport, renderer)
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
            for ((cell, state), bounds) in self
                .cells
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                cell.as_widget_mut()
                    .operate(state, bounds, renderer, operation);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_that_fit_share_one_row() {
        assert_eq!(balanced_column_count(3, 100.0, 10.0, 320.0), 3);
    }

    #[test]
    fn cells_that_do_not_fit_wrap_into_balanced_rows() {
        assert_eq!(balanced_column_count(4, 100.0, 10.0, 320.0), 2);
        assert_eq!(balanced_column_count(6, 100.0, 10.0, 320.0), 3);
    }

    #[test]
    fn a_cell_wider_than_the_grid_keeps_its_own_row() {
        assert_eq!(balanced_column_count(2, 500.0, 10.0, 320.0), 1);
    }
}
