use iced::mouse::ScrollDelta;

const GTK_SURFACE_UNIT_DISCRETE_MAPPING_PX: f32 = 10.0;
const GTK_DISCRETE_STEP_THRESHOLD_LINES: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollStepAccumulator {
    pending_px: f32,
    pending_lines: f32,
    latest_lines: f32,
}

pub fn scroll_steps(accumulator: &mut ScrollStepAccumulator, delta: ScrollDelta) -> Option<f32> {
    let whole_steps = match delta {
        ScrollDelta::Lines { y, .. } => {
            if accumulator.latest_lines * y < 0.0 {
                accumulator.pending_lines = 0.0;
            }
            accumulator.latest_lines = y;
            accumulator.pending_lines += y;
            if accumulator.pending_lines.abs() < GTK_DISCRETE_STEP_THRESHOLD_LINES {
                return None;
            }
            let truncated_lines = accumulator.pending_lines.trunc();
            let whole_lines = if truncated_lines == 0.0 {
                accumulator.pending_lines.signum()
            } else {
                truncated_lines
            };
            accumulator.pending_lines -= whole_lines;
            whole_lines
        }
        ScrollDelta::Pixels { y, .. } => {
            accumulator.pending_px += y;
            let whole_steps =
                (accumulator.pending_px / GTK_SURFACE_UNIT_DISCRETE_MAPPING_PX).trunc();
            accumulator.pending_px -= whole_steps * GTK_SURFACE_UNIT_DISCRETE_MAPPING_PX;
            whole_steps
        }
    };
    (whole_steps != 0.0).then_some(whole_steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixels(vertical_px: f32) -> ScrollDelta {
        ScrollDelta::Pixels {
            x: 0.0,
            y: vertical_px,
        }
    }

    fn lines(vertical_lines: f32) -> ScrollDelta {
        ScrollDelta::Lines {
            x: 0.0,
            y: vertical_lines,
        }
    }

    #[test]
    fn pixels_step_every_ten_and_keep_the_remainder() {
        let mut accumulator = ScrollStepAccumulator::default();
        assert_eq!(scroll_steps(&mut accumulator, pixels(25.0)), Some(2.0));
        assert_eq!(scroll_steps(&mut accumulator, pixels(4.0)), None);
        assert_eq!(scroll_steps(&mut accumulator, pixels(1.0)), Some(1.0));
    }

    #[test]
    fn quarter_lines_add_up_to_one_step() {
        let mut accumulator = ScrollStepAccumulator::default();
        let stepped: Vec<_> = [0.25; 4]
            .into_iter()
            .filter_map(|quarter_line| scroll_steps(&mut accumulator, lines(quarter_line)))
            .collect();
        assert_eq!(stepped, [1.0]);
    }

    #[test]
    fn whole_line_notches_step_once_each() {
        let mut accumulator = ScrollStepAccumulator::default();
        assert_eq!(scroll_steps(&mut accumulator, lines(1.0)), Some(1.0));
        assert_eq!(scroll_steps(&mut accumulator, lines(-1.0)), Some(-1.0));
    }

    #[test]
    fn direction_flip_resets_pending_lines() {
        let mut accumulator = ScrollStepAccumulator::default();
        assert_eq!(scroll_steps(&mut accumulator, lines(0.25)), None);
        assert_eq!(scroll_steps(&mut accumulator, lines(-0.25)), None);
        assert_eq!(scroll_steps(&mut accumulator, lines(-0.25)), Some(-1.0));
    }
}
