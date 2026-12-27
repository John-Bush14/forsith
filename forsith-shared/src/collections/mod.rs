pub mod hashmap;

pub mod btree;

pub mod inline;

pub mod set;

pub trait Map<K, Q: ?Sized, V> {
    fn insert(&mut self, key: K, value: V) -> Option<V>;

    fn get(&self, key: &Q) -> Option<&V>;

    fn get_mut(&mut self, key: &Q) -> Option<&mut V>;

    fn remove(&mut self, key: &Q) -> Option<V>;
}
