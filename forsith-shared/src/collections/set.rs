use crate::collections::Map;

#[derive(Default)]
pub struct Set<K, M> {
    map: M,
    phantom: core::marker::PhantomData<K>,
}

impl<K, M> Set<K, M> {
    #[must_use]
    pub fn new() -> Self
    where
        Self: Default,
    {
        Self::default()
    }

    pub fn insert(&mut self, value: K) -> bool
        where M: Map<K, K, ()>
    {
        self.map.insert(value, ()).is_none()
    }

    pub fn contains<Q: ?Sized>(&self, value: &Q) -> bool
        where M: Map<K, Q, ()>
    {
        self.map.get(value).is_some()
    }

    pub fn remove<Q: ?Sized>(&mut self, value: &Q) -> bool
        where
            M: Map<K, Q, ()>,
    {
        self.map.remove(value).is_some()
    }
}
