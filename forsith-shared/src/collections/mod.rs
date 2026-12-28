pub mod hashmap;

pub mod btree;

pub mod inline;

pub mod set;

pub trait Map<K, V> {
    fn insert(&mut self, key: K, value: V) -> Option<V>;

    fn get<Q: ?Sized>(&self, key: &Q) -> Option<&V>
    where
        Self: VarKeyMap<K, V, Q>,
    {
        <Self as VarKeyMap<K, V, Q>>::get(self, key)
    }

    fn get_mut<Q: ?Sized>(&mut self, key: &Q) -> Option<&mut V>
    where
        Self: VarKeyMap<K, V, Q>,
    {
        <Self as VarKeyMap<K, V, Q>>::get_mut(self, key)
    }

    fn remove<Q: ?Sized>(&mut self, key: &Q) -> Option<V>
    where
        Self: VarKeyMap<K, V, Q>,
    {
        <Self as VarKeyMap<K, V, Q>>::remove(self, key)
    }
}

pub trait VarKeyMap<K, V, Q: ?Sized = K>: Map<K, V> {
    fn get(&self, key: &Q) -> Option<&V>;

    fn get_mut(&mut self, key: &Q) -> Option<&mut V>;

    fn remove(&mut self, key: &Q) -> Option<V>;
}
