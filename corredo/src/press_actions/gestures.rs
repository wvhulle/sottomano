use std::borrow::Cow;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MouseGesture {
    LeftClick,
    MiddleClick,
    RightClick,
    Scroll,
}

#[derive(Debug, Clone)]
pub struct Gesture<Handler> {
    pub gesture: MouseGesture,
    pub does: Cow<'static, str>,
    pub handler: Handler,
}

impl<Handler> Gesture<Handler> {
    pub fn new(
        gesture: MouseGesture,
        does: impl Into<Cow<'static, str>>,
        handler: Handler,
    ) -> Self {
        Self {
            gesture,
            does: does.into(),
            handler,
        }
    }
}

impl<Handler> From<&Gesture<Handler>> for PressAction {
    fn from(gesture: &Gesture<Handler>) -> Self {
        PressAction {
            gesture: gesture.gesture,
            does: gesture.does.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PressAction {
    pub gesture: MouseGesture,
    pub does: Cow<'static, str>,
}
