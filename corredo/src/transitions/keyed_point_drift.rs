use std::{collections::HashMap, convert::identity, hash::Hash};

use iced::{
    Animation, Point,
    time::{Duration, Instant},
};

use super::{MotionState, combined_motion, eased_animation};

struct PointDrift {
    x: Animation<f32>,
    y: Animation<f32>,
    target: Point,
    at: Point,
}

impl PointDrift {
    fn resting_at(point: Point, duration: Duration) -> Self {
        Self {
            x: eased_animation(point.x, duration),
            y: eased_animation(point.y, duration),
            target: point,
            at: point,
        }
    }

    fn advance(&mut self, frame: Instant) {
        self.x.go_mut(self.target.x, frame);
        self.y.go_mut(self.target.y, frame);
        self.at = Point::new(
            self.x.interpolate_with(identity, frame),
            self.y.interpolate_with(identity, frame),
        );
    }
}

pub struct KeyedPointDrifts<Key> {
    by_key: HashMap<Key, PointDrift>,
}

impl<Key> Default for KeyedPointDrifts<Key> {
    fn default() -> Self {
        Self {
            by_key: HashMap::new(),
        }
    }
}

impl<Key: Clone + Eq + Hash> KeyedPointDrifts<Key> {
    pub fn aim(&mut self, keys: &[Key], targets: &[Point], motion: Duration) -> Vec<Point> {
        self.by_key.retain(|key, _| keys.contains(key));
        keys.iter()
            .zip(targets)
            .map(|(key, target)| {
                let drift = self
                    .by_key
                    .entry(key.clone())
                    .or_insert_with(|| PointDrift::resting_at(*target, motion));
                drift.target = *target;
                drift.at
            })
            .collect()
    }

    pub fn advance(&mut self, frame: Instant) -> MotionState {
        self.by_key
            .values_mut()
            .for_each(|drift| drift.advance(frame));
        combined_motion(
            self.by_key
                .values()
                .flat_map(|drift| [&drift.x, &drift.y]),
            frame,
        )
    }
}
