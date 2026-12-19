use iced_widget::core::{Point, Rectangle, Size};

use crate::{
    controller_front_artwork::{anchor_point, body_size},
    controller_model::ControllerModel,
    diagram_anchor::DiagramAnchor,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CalloutSide {
    Left,
    Right,
}

impl CalloutSide {
    pub(crate) fn nearest_body_half(model: ControllerModel, anchor: DiagramAnchor) -> Self {
        if anchor_point(model, anchor).x < body_size(model).width / 2.0 {
            CalloutSide::Left
        } else {
            CalloutSide::Right
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DiagramMetrics {
    pub scale: f32,
    pub row_height: f32,
    pub row_gap: f32,
    pub gutter: f32,
    pub stub: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LeaderLine {
    pub label_end: Point,
    pub bend: Point,
    pub anchor: Point,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CalloutLayout {
    pub tops: Vec<f32>,
    pub body: Rectangle,
    pub art_size: Size,
    pub leaders: Vec<LeaderLine>,
}

struct StackedCallout {
    anchor_index: usize,
    top: f32,
}

fn stacked_tops(
    model: ControllerModel,
    anchors: &[DiagramAnchor],
    side: CalloutSide,
    metrics: DiagramMetrics,
) -> Vec<StackedCallout> {
    let desired_top = |anchor: DiagramAnchor| {
        anchor_point(model, anchor).y * metrics.scale - metrics.row_height / 2.0
    };
    let mut members: Vec<usize> = (0..anchors.len())
        .filter(|&index| CalloutSide::nearest_body_half(model, anchors[index]) == side)
        .collect();
    members.sort_by(|&upper_index, &lower_index| {
        desired_top(anchors[upper_index]).total_cmp(&desired_top(anchors[lower_index]))
    });
    let pitch = metrics.row_height + metrics.row_gap;
    let block_top = |block: &[usize]| {
        let mean = block
            .iter()
            .enumerate()
            .map(|(offset, &index)| desired_top(anchors[index]) - offset as f32 * pitch)
            .sum::<f32>()
            / block.len() as f32;
        mean.max(0.0)
    };
    let mut blocks: Vec<(Vec<usize>, f32)> = Vec::new();
    for index in members {
        blocks.push((vec![index], desired_top(anchors[index]).max(0.0)));
        while let [.., (previous, previous_top), (_, last_top)] = blocks.as_slice()
            && previous_top + previous.len() as f32 * pitch > *last_top
        {
            let (last, _) = blocks.pop().unwrap_or_else(|| unreachable!());
            let (previous, previous_top) = blocks.last_mut().unwrap_or_else(|| unreachable!());
            previous.extend(last);
            *previous_top = block_top(previous);
        }
    }
    blocks
        .into_iter()
        .flat_map(|(block, top)| {
            block
                .into_iter()
                .enumerate()
                .map(move |(offset, anchor_index)| StackedCallout {
                    anchor_index,
                    top: top + offset as f32 * pitch,
                })
        })
        .collect()
}

pub(crate) fn callout_layout(
    model: ControllerModel,
    anchors: &[DiagramAnchor],
    metrics: DiagramMetrics,
) -> CalloutLayout {
    let body = Rectangle::new(
        Point::new(metrics.gutter, 0.0),
        body_size(model) * metrics.scale,
    );
    let mut tops = vec![0.0; anchors.len()];
    for side in [CalloutSide::Left, CalloutSide::Right] {
        for stacked in stacked_tops(model, anchors, side, metrics) {
            tops[stacked.anchor_index] = stacked.top;
        }
    }
    let art_width = body.width + 2.0 * metrics.gutter;
    let leaders = anchors
        .iter()
        .zip(&tops)
        .map(|(&anchor, &top)| {
            let row = top + metrics.row_height / 2.0;
            let point = anchor_point(model, anchor);
            let (edge, stub) = match CalloutSide::nearest_body_half(model, anchor) {
                CalloutSide::Left => (0.0, metrics.stub),
                CalloutSide::Right => (art_width, -metrics.stub),
            };
            LeaderLine {
                label_end: Point::new(edge, row),
                bend: Point::new(edge + stub, row),
                anchor: Point::new(
                    body.x + point.x * metrics.scale,
                    body.y + point.y * metrics.scale,
                ),
            }
        })
        .collect();
    let height = tops
        .iter()
        .map(|top| top + metrics.row_height)
        .fold(body.height, f32::max);
    CalloutLayout {
        tops,
        body,
        art_size: Size::new(art_width, height),
        leaders,
    }
}
