use std::{
    any::Any,
    fmt::{self, Debug, Display, Formatter},
    hash::{Hash, Hasher},
    sync::Arc,
};

pub trait ChildIdentity: Any + Debug + Display + Send + Sync {
    fn equals(&self, other: &dyn ChildIdentity) -> bool;

    fn feed_hasher(&self, hasher: &mut dyn Hasher);
}

impl<Key: Any + Debug + Display + Eq + Hash + Send + Sync> ChildIdentity for Key {
    fn equals(&self, other: &dyn ChildIdentity) -> bool {
        let other: &dyn Any = other;
        other.downcast_ref::<Key>() == Some(self)
    }

    fn feed_hasher(&self, mut hasher: &mut dyn Hasher) {
        self.hash(&mut hasher);
    }
}

#[derive(Clone)]
pub struct ErasedChildKey(Arc<dyn ChildIdentity>);

impl ErasedChildKey {
    pub fn erasing(child_key: impl ChildIdentity) -> Self {
        Self(Arc::new(child_key))
    }

    #[must_use]
    pub fn typed<Key: Any>(&self) -> Option<&Key> {
        let child_key: &dyn Any = &*self.0;
        child_key.downcast_ref()
    }
}

impl PartialEq for ErasedChildKey {
    fn eq(&self, other: &Self) -> bool {
        (*self.0).equals(&*other.0)
    }
}

impl Eq for ErasedChildKey {}

impl Hash for ErasedChildKey {
    fn hash<State: Hasher>(&self, state: &mut State) {
        (*self.0).feed_hasher(state);
    }
}

impl Debug for ErasedChildKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        Debug::fmt(&*self.0, formatter)
    }
}

impl Display for ErasedChildKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(&*self.0, formatter)
    }
}
