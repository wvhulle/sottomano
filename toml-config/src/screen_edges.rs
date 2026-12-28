use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VEdge {
    Top,
    Center,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HEdge {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Position {
    Top,
    Bottom,
    Left,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PerEdge<Value> {
    pub top: Value,
    pub bottom: Value,
    pub sidebar: Value,
}

impl<Value> PerEdge<Value> {
    pub fn built_per_edge(value_at: impl Fn(Position) -> Value) -> Self {
        Self {
            top: value_at(Position::Top),
            bottom: value_at(Position::Bottom),
            sidebar: value_at(Position::Left),
        }
    }

    #[must_use]
    pub const fn edge(&self, position: Position) -> &Value {
        match position {
            Position::Top => &self.top,
            Position::Bottom => &self.bottom,
            Position::Left => &self.sidebar,
        }
    }

    pub const fn edge_mut(&mut self, position: Position) -> &mut Value {
        match position {
            Position::Top => &mut self.top,
            Position::Bottom => &mut self.bottom,
            Position::Left => &mut self.sidebar,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Value> {
        [&self.top, &self.bottom, &self.sidebar].into_iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Value> {
        [&mut self.top, &mut self.bottom, &mut self.sidebar].into_iter()
    }
}
