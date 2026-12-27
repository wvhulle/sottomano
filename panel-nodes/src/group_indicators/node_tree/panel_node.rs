use std::{fmt::Display, ops::Index};

pub trait PanelNode:
    Display + Index<<Self as PanelNode>::ChildKey, Output = <Self as PanelNode>::Child>
{
    type ChildKey: Clone + Ord;
    type Child: ?Sized;
    type ChildMessage: 'static;
    type ChildInput<'parent>: Copy;
    type Message: 'static;

    fn child_keys(&self) -> impl Iterator<Item = Self::ChildKey>;
}
