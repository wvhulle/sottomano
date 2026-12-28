use std::{any::Any, fmt::Display};

pub trait ChildIdentity: Any + Display {}

impl<ChildKey: Any + Display> ChildIdentity for ChildKey {}
