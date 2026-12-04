use iced::border::Radius;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListEndCorners {
    frame_corners: Radius,
    item_count: usize,
}

impl ListEndCorners {
    #[must_use]
    pub fn new(item_count: usize, frame_corners: Radius) -> Self {
        Self {
            frame_corners,
            item_count,
        }
    }

    #[must_use]
    pub fn radius_at(self, position: usize) -> Radius {
        let frame = self.frame_corners;
        let top = if position == 0 {
            Radius {
                top_left: frame.top_left,
                top_right: frame.top_right,
                ..Radius::default()
            }
        } else {
            Radius::default()
        };
        if position + 1 == self.item_count {
            Radius {
                bottom_left: frame.bottom_left,
                bottom_right: frame.bottom_right,
                ..top
            }
        } else {
            top
        }
    }
}
