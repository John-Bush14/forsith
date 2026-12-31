use crate::{bit::Bitmask, collections::Map, hashing::RandomState};
use core::{
    borrow::Borrow,
    fmt::Debug,
    hash::{BuildHasher, Hash},
    mem::MaybeUninit,
    simd::{Simd, cmp::SimdPartialEq},
};
use forsith_base::buffer::Buffer;

pub trait Equivalent<T: ?Sized> {
    fn equivalent(&self, other: &T) -> bool;
}

impl<T, U> Equivalent<U> for T
where
    T: ?Sized + PartialEq,
    U: ?Sized + PartialEq + Borrow<T>,
{
    fn equivalent(&self, other: &U) -> bool {
        self == other.borrow()
    }
}

#[allow(type_alias_bounds)]
pub type HashMap<K: Hash, V, H = RandomState> = SwissTable<K, V, H>;

pub struct SwissTable<K: Hash + PartialEq, V, H: BuildHasher = RandomState> {
    hash_builder: H,
    content: Buffer<u8>,
    bitmask: usize,
    growth_left: usize,
    _key: core::marker::PhantomData<K>,
    _value: core::marker::PhantomData<V>,
}

impl<K: Hash + PartialEq + Debug, V: Debug, H: BuildHasher> Debug for SwissTable<K, V, H> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SwissTable")
            .field("capacity", &self.capacity())
            .field("growth_left", &self.growth_left)
            .field("entries", &self.iter_key_values().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl<K: Hash + PartialEq, V, H: BuildHasher> Drop for SwissTable<K, V, H> {
    fn drop(&mut self) {
        self.drop_items();

        unsafe {
            core::mem::take(&mut self.content).drop_with_align(core::mem::align_of::<(K, V)>());
        };
    }
}

impl<K: Hash + PartialEq, V, H: Default + BuildHasher> Default for SwissTable<K, V, H> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Hash + PartialEq, V, H: Default + BuildHasher> SwissTable<K, V, H> {
    #[must_use]
    pub fn new() -> Self {
        Self::new_with_hasher(H::default())
    }

    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self::with_capacity_and_hasher(capacity, H::default())
    }
}

impl<K, V, H> Map<K, V> for SwissTable<K, V, H>
where
    K: Hash + PartialEq,
    H: BuildHasher,
{
    fn insert(&mut self, key: K, val: V) -> Option<V> {
        self.grow_if_needed();

        let (h1, h2) = Self::split_hash(self.hash_builder.hash_one(&key));
        let mut deleted_index = None;

        let mut prober = self
            .probe(h1)
            .expect("Should never be empty as just grew if needed");

        loop {
            let group = prober.next(self);

            for bit in group.bitmask(Tag::entry(h2)) {
                let (k, v) = self.get_key_value_mut(prober.kv_index(bit));

                if *k == key {
                    return Some(core::mem::replace(v, val));
                }
            }

            if let Some(empty) = group.bitmask(Tag::EMPTY).next_one() {
                let index = deleted_index.unwrap_or_else(|| {
                    self.growth_left -= 1;

                    prober.group_index(empty)
                });

                self.set_tag(index, Tag::entry(h2));
                self.set_key_value(index.into(), (key, val));

                return None;
            }

            if deleted_index.is_none()
                && let Some(deleted) = group.bitmask(Tag::DELETED).next_one()
            {
                deleted_index = Some(prober.group_index(deleted));
            }
        }
    }
}

impl<K, V, Q, H> super::VarKeyMap<K, V, Q> for SwissTable<K, V, H>
where
    K: Hash + PartialEq,
    Q: ?Sized + Equivalent<K> + Hash,
    H: BuildHasher,
{
    fn get(&self, key: &Q) -> Option<&V> {
        self.get_kv(key).map(|(_, v)| v)
    }

    fn get_mut(&mut self, key: &Q) -> Option<&mut V> {
        self.find_kvindex(key)
            .map(|kv_index| &mut self.get_key_value_mut(kv_index).1)
    }

    fn remove(&mut self, key: &Q) -> Option<V> {
        let kv_index = self.find_kvindex(key)?;

        let group_index: GroupIndex = kv_index.into();
        group_index.set_tag(&mut self.content, Tag::DELETED);

        let v = &mut self.get_key_value_mut(kv_index).1;

        unsafe {
            Some(
                core::mem::replace(
                    &mut *core::ptr::from_mut::<V>(v).cast::<MaybeUninit<V>>(),
                    MaybeUninit::uninit(),
                )
                .assume_init(),
            )
        }
    }
}

// public interface
impl<K: Hash + PartialEq, V, H: BuildHasher> SwissTable<K, V, H> {
    pub fn new_with_hasher(hash_builder: H) -> Self {
        Self {
            hash_builder,
            content: Buffer::new(),
            bitmask: 0,
            growth_left: 0,
            _key: core::marker::PhantomData,
            _value: core::marker::PhantomData,
        }
    }

    pub fn with_capacity_and_hasher(capacity: usize, hash_builder: H) -> Self {
        let mut table = Self::new_with_hasher(hash_builder);
        table.realloc_buffer(capacity);
        table
    }

    pub fn clear(&mut self) {
        self.drop_items();

        self.content.fill(Tag::EMPTY.byte());
        self.set_growth_left(self.capacity());
    }

    #[must_use]
    pub const fn growth_left(&self) -> usize {
        self.growth_left
    }

    pub fn get_kv<Q>(&self, key: &Q) -> Option<&(K, V)>
    where
        Q: ?Sized + Equivalent<K> + Hash,
    {
        self.find_kvindex(key)
            .map(|kv_index| self.get_key_value(kv_index))
    }

    /// Resize the hash table to the nearest multiple of 16 and power of 2 greater than or equal to
    /// `new_capacity`. Rehashes all existing entries into the new table.
    pub fn resize(&mut self, new_capacity: usize) {
        let old_capacity = self.capacity();
        let old_content = self.realloc_buffer(new_capacity);

        self.rehash_from(&old_content, old_capacity);
    }

    pub fn capacity(&self) -> usize {
        self.content.len() / (1 + core::mem::size_of::<(K, V)>())
    }

    pub fn iter_key_values(&self) -> impl Iterator<Item = &(K, V)> {
        self.iter_kvindices()
            .map(|kv_index| self.get_key_value(kv_index))
    }

    pub fn iter_values(&self) -> impl Iterator<Item = &V> {
        self.iter_key_values().map(|(_, v)| v)
    }

    pub fn iter_key_values_mut(&mut self) -> impl Iterator<Item = (&K, &mut V)> {
        self.iter_kvindices().map(|kv_index| {
            #[allow(invalid_reference_casting)]
            let (k, v) = unsafe { &mut *(&raw const *self).cast_mut() }.get_key_value_mut(kv_index);

            (&*k, v)
        })
    }

    pub fn iter_values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.iter_key_values_mut().map(|(_, v)| v)
    }

    pub fn iter_keys(&self) -> impl Iterator<Item = &K> {
        self.iter_key_values().map(|(k, _)| k)
    }
}

// private interface
impl<K: Hash + PartialEq, V, H: BuildHasher> SwissTable<K, V, H> {
    const MAX_LOAD_FACTOR: u8 = 85;

    const fn set_growth_left(&mut self, capacity: usize) {
        self.growth_left = capacity * Self::MAX_LOAD_FACTOR as usize / 100;
    }

    fn realloc_buffer(&mut self, new_capacity: usize) -> Buffer<u8> {
        let capacity = Self::choose_capacity(new_capacity);
        self.set_bitmask(capacity);
        self.set_growth_left(capacity);

        core::mem::replace(&mut self.content, unsafe {
            Buffer::from_size_align(
                capacity * (1 + core::mem::size_of::<(K, V)>()),
                core::mem::align_of::<(K, V)>(),
                Tag::EMPTY.byte(),
            )
        })
    }

    fn drop_items(&mut self) {
        self.iter_key_mut_values_mut().for_each(|(k, v)| unsafe {
            core::ptr::drop_in_place(k);
            core::ptr::drop_in_place(v);
        });
    }

    fn iter_key_mut_values_mut(&mut self) -> impl Iterator<Item = &mut (K, V)> {
        self.iter_kvindices().map(|kv_index| {
            #[allow(invalid_reference_casting)]
            unsafe { &mut *(&raw const *self).cast_mut() }.get_key_value_mut(kv_index)
        })
    }

    fn rehash_from(&mut self, old_content: &Buffer<u8>, old_capacity: usize) {
        for (i, group) in Group::iter_all(old_capacity, old_content).enumerate() {
            for bit in !(group.bitmask(Tag::EMPTY) | group.bitmask(Tag::DELETED)) {
                self.growth_left -= 1;

                let index = GroupIndex::new(i, bit);
                let h2 = index.get_tag(old_content).h2();

                let kv = KvIndex::<K, V>::from_group_index(index).get_kv(old_content);
                self.insert_rehash(kv, h2);
            }
        }
    }

    fn iter_kvindices(&self) -> impl Iterator<Item = KvIndex<K, V>> {
        Group::iter_all(self.capacity(), &self.content)
            .enumerate()
            .flat_map(|(i, group)| {
                (!(group.bitmask(Tag::EMPTY) | group.bitmask(Tag::DELETED)))
                    .map(move |bit| KvIndex::new(i, bit))
            })
    }

    fn choose_capacity(capacity: usize) -> usize {
        capacity.next_power_of_two().max(Group::SIZE)
    }

    const fn set_bitmask(&mut self, capacity: usize) {
        let groups = capacity / Group::SIZE;
        let needed_bits = groups.bit_width() - 1;
        self.bitmask = (1 << needed_bits) - 1;
    }

    #[inline(always)]
    fn find_kvindex<Q>(&self, key: &Q) -> Option<KvIndex<K, V>>
    where
        Q: ?Sized + Equivalent<K> + Hash,
    {
        let (h1, h2) = Self::split_hash(self.hash_builder.hash_one(key));

        let mut prober = self.probe(h1)?;
        loop {
            let group = prober.next(self);

            for bit in group.bitmask(Tag::entry(h2)) {
                let kv_index = prober.kv_index(bit);

                let (k, _) = self.get_key_value(kv_index);

                if core::hint::likely(key.equivalent(k)) {
                    return Some(kv_index);
                }
            }

            if core::hint::likely(group.bitmask(Tag::EMPTY) != Bitmask::EMPTY) {
                return None;
            }
        }
    }

    fn insert_rehash(&mut self, kv: &(K, V), h2: u8) {
        let (h1, _) = Self::split_hash(self.hash_builder.hash_one(&kv.0));

        let mut prober = self
            .probe(h1)
            .expect("Should always have a prober when rehashing into a larger table");
        loop {
            let group = prober.next(self);

            if let Some(empty) = group.bitmask(Tag::EMPTY).next_one() {
                let group_index = prober.group_index(empty);
                self.set_tag(group_index, Tag::entry(h2));

                let kvnew = self.get_key_value_mut(group_index.into());
                unsafe {
                    core::ptr::copy_nonoverlapping(kv, kvnew, 1);
                }

                return;
            }
        }
    }

    fn split_hash(hash: u64) -> (u64, u8) {
        (
            hash.wrapping_shr(7),
            u8::try_from(hash & ((1 << 7) - 1)).unwrap(),
        )
    }

    fn probe(&self, h1: u64) -> Option<Prober> {
        if self.capacity() == 0 {
            return None;
        }

        Some(Prober::new(h1, self))
    }

    fn set_tag(&mut self, index: GroupIndex, tag: Tag) {
        index.set_tag(&mut self.content, tag);
    }

    fn get_key_value(&self, index: KvIndex<K, V>) -> &(K, V) {
        index.get_kv(&self.content)
    }

    fn set_key_value(&mut self, index: KvIndex<K, V>, kv: (K, V)) {
        let kv_mut = self.get_key_value_mut(index);
        unsafe {
            core::ptr::write(kv_mut, kv);
        }
    }

    fn get_key_value_mut(&mut self, index: KvIndex<K, V>) -> &mut (K, V) {
        index.get_kv_mut(&mut self.content)
    }

    fn load_group(&self, group_index: usize) -> Group {
        Group::load_from(&self.content, group_index)
    }

    fn grow_if_needed(&mut self) {
        if self.growth_left == 0 {
            self.resize(self.capacity() * 2);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct GroupIndex(usize);
impl GroupIndex {
    #[must_use]
    pub const fn new(group_index: usize, bit: u8) -> Self {
        Self(group_index * Group::SIZE + bit as usize)
    }

    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }

    pub fn get_tag(self, content: &[u8]) -> Tag {
        Tag::from(content[self.index()])
    }

    pub const fn set_tag(self, content: &mut [u8], tag: Tag) {
        content[self.index()] = tag.byte();
    }

    pub const fn from_kv_index<K, V>(kv_index: KvIndex<K, V>) -> Self {
        Self(kv_index.index() / KvIndex::<K, V>::KV_SIZE - 1)
    }
}

impl<K, V> From<KvIndex<K, V>> for GroupIndex {
    fn from(kv_index: KvIndex<K, V>) -> Self {
        Self::from_kv_index(kv_index)
    }
}

impl<K, V> From<GroupIndex> for KvIndex<K, V> {
    fn from(index: GroupIndex) -> Self {
        Self::from_group_index(index)
    }
}

impl<K, V> Clone for KvIndex<K, V> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<K, V> Copy for KvIndex<K, V> {}

impl<K, V> core::fmt::Debug for KvIndex<K, V> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("KvIndex")
            .field(&self.0)
            .field(&core::any::type_name::<(K, V)>())
            .finish()
    }
}

#[derive(PartialEq, Eq)]
struct KvIndex<K, V>(usize, core::marker::PhantomData<(K, V)>);
impl<K, V> KvIndex<K, V> {
    const KV_SIZE: usize = core::mem::size_of::<(K, V)>();

    #[must_use]
    pub const fn new(group_index: usize, bit: u8) -> Self {
        Self(
            (group_index * Group::SIZE + bit as usize + 1) * Self::KV_SIZE,
            core::marker::PhantomData,
        )
    }

    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }

    pub const fn from_group_index(index: GroupIndex) -> Self {
        Self(
            (index.index() + 1) * Self::KV_SIZE,
            core::marker::PhantomData,
        )
    }

    pub fn get_kv(self, content: &[u8]) -> &(K, V) {
        let start = content.len() - self.index();
        let slice = &content[start..start + Self::KV_SIZE];
        unsafe { &*(slice.as_ptr().cast::<(K, V)>()) }
    }

    pub fn get_kv_mut(self, content: &mut [u8]) -> &mut (K, V) {
        let start = content.len() - self.index();
        let slice = &mut content[start..start + Self::KV_SIZE];
        unsafe { &mut *(slice.as_mut_ptr().cast::<(K, V)>()) }
    }
}

struct Prober {
    accumulator: usize,
    group_start: usize,
}
impl Prober {
    #[allow(clippy::missing_panics_doc)]
    pub fn new<K: Hash + PartialEq, V, H: BuildHasher>(
        h1: u64,
        hashmap: &SwissTable<K, V, H>,
    ) -> Self {
        Self {
            accumulator: 1,
            group_start: usize::try_from(h1 & hashmap.bitmask as u64)
                .expect("not expecting a bitmask larger than usize"),
        }
    }

    #[must_use]
    pub const fn group_index(&self, bit: u8) -> GroupIndex {
        GroupIndex::new(self.group_start, bit)
    }

    pub const fn kv_index<K, V>(&self, bit: u8) -> KvIndex<K, V> {
        KvIndex::new(self.group_start, bit)
    }

    #[allow(clippy::missing_panics_doc)] // shouldn't panic if hashmap.bitmask is correct
    pub fn next<K: Hash + PartialEq, V, H: BuildHasher>(
        &mut self,
        hashmap: &SwissTable<K, V, H>,
    ) -> Group {
        self.group_start += self.accumulator;
        self.group_start &= hashmap.bitmask;
        self.accumulator += 1;

        hashmap.load_group(self.group_start)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct Tag(u8);

impl From<u8> for Tag {
    fn from(byte: u8) -> Self {
        Self::from_byte(byte)
    }
}

impl From<Tag> for u8 {
    fn from(tag: Tag) -> Self {
        tag.byte()
    }
}

impl Tag {
    pub const EMPTY: Self = Self(0b1111_1111);
    pub const DELETED: Self = Self(0b1111_1110);

    /// # Panics
    /// Panics if the byte is not a valid tag (i.e. if the highest bit is set and the byte is not
    /// EMPTY or DELETED)
    #[must_use]
    pub fn from_byte(byte: u8) -> Self {
        #[cfg(debug_assertions)]
        assert!(
            !(byte >= 0b1000_0000 && !(byte == Self::EMPTY.byte() || byte == Self::DELETED.byte())),
            "Tried to create a tag from a byte that is not a valid tag: {byte:#010b}"
        );

        Self(byte)
    }

    #[must_use]
    pub const fn byte(&self) -> u8 {
        self.0
    }

    /// # Panics
    /// Panics if 'h2' takes more than 7 bits
    #[must_use]
    pub const fn entry(h2: u8) -> Self {
        #[cfg(debug_assertions)]
        assert!(h2 < 0b1000_0000, "h2 must be less than 0b1000_0000");

        Self(h2)
    }

    /// # Panics
    /// Panics if tag is empty or deleted (i.e. if the highest bit is set)
    #[must_use]
    pub const fn h2(&self) -> u8 {
        #[cfg(debug_assertions)]
        assert!(
            self.0 < 0b1000_0000,
            "Tried to get h2 from a tag that is not a valid entry"
        );

        self.0
    }
}

// Represents a group of 16 tags in the hash map
struct Group(Simd<u8, 16>);
impl Group {
    const SIZE: usize = 16;

    fn iter_all(capacity: usize, content: &[u8]) -> impl Iterator<Item = Self> + '_ {
        (0..capacity / Self::SIZE).map(move |i| Self::load_from(content, i))
    }

    #[must_use]
    const fn load(slice: &[u8]) -> Self {
        Self(Simd::from_slice(slice))
    }

    #[must_use]
    pub fn load_from(slice: &[u8], index: usize) -> Self {
        let start = index * Self::SIZE;
        let end = start + Self::SIZE;
        Self::load(&slice[start..end])
    }

    #[allow(clippy::missing_panics_doc)]
    #[must_use]
    pub fn bitmask(&self, tag: Tag) -> Bitmask {
        let mask = self.0.simd_eq(Simd::splat(tag.0));
        Bitmask::new(mask.to_bitmask().try_into().unwrap())
    }
}

#[cfg(test)]
mod tests {
    use crate::hashing::StateHasher;
    use forsith_proc::paste;

    use super::*;

    struct CollisionHasher(u64);
    impl core::hash::Hasher for CollisionHasher {
        fn write(&mut self, _bytes: &[u8]) {}
        fn finish(&self) -> u64 {
            self.0
        }
    }

    impl StateHasher for CollisionHasher {
        fn new(state: u64) -> Self {
            Self(state)
        }
    }

    macro_rules! define_tests {
        ($($fn:ident)+) => {
            $(paste! {
                #[test]
                fn [<test_ $fn _with_collisions>]() {
                    $fn::<RandomState<CollisionHasher>>();
                }

                #[test]
                fn [<test_ $fn>]() {
                    $fn::<RandomState>();
                }
            })+
        }
    }

    define_tests!(
        inserts_and_reads_u32_string_values
        overwrite_existing_entries
        removes_entries_without_disturbing_the_rest
        remove_and_downsize
        large_keys
        large_values
        with_capacity
        clear_and_reuse
    );

    fn inserts_and_reads_u32_string_values<H: BuildHasher + Default>() {
        let mut table = SwissTable::<u32, String, H>::new();

        for i in 10..70 {
            let key = i;
            let value = i.to_string();

            assert_eq!(table.insert(key, value), None);
        }

        for i in 10..70 {
            assert_eq!(table.get(&i), Some(&i.to_string()));
        }

        for i in (0..10u32).chain(70..100u32) {
            assert_eq!(table.get(&i), None);
        }
    }

    fn overwrite_existing_entries<H: BuildHasher + Default>() {
        let mut table = SwissTable::<u32, u32, H>::new();

        for i in 0..50u32 {
            assert_eq!(table.insert(i, i * 10), None);
        }

        for i in 0..40u32 {
            assert_eq!(table.insert(i, i * 20), Some(i * 10));
        }

        for i in 0..40u32 {
            assert_eq!(table.get(&i), Some(&(i * 20)));
        }

        for i in 40..50u32 {
            assert_eq!(table.get(&i), Some(&(i * 10)));
        }
    }

    fn removes_entries_without_disturbing_the_rest<H: BuildHasher + Default>() {
        let mut table = SwissTable::<u32, u32, H>::new();

        for i in 0..50u32 {
            table.insert(i, i * 10);
        }

        assert_eq!(table.remove(&25), Some(250));
        assert_eq!(table.get(&25), None);
        assert_eq!(table.remove(&25), None);

        for i in 0..50u32 {
            if i == 25 {
                continue;
            }
            assert_eq!(table.get(&i), Some(&(i * 10)));
        }
    }

    fn with_capacity<H: BuildHasher + Default>() {
        let mut table = SwissTable::<u32, u32, H>::with_capacity(512);

        for i in 0..400 {
            table.insert(i, i * 10);
        }

        assert_eq!(table.capacity(), 512);
    }

    fn remove_and_downsize<H: BuildHasher + Default>() {
        let mut table = SwissTable::<u32, u32, H>::with_capacity(512);

        for i in 0..400 {
            table.insert(i, i * 10);
        }

        for i in 200..400 {
            table.remove(&i);
        }

        assert_eq!(table.capacity(), 512);

        table.resize(256);

        assert_eq!(table.capacity(), 256);

        for i in 0..200 {
            assert_eq!(table.get(&i), Some(&(i * 10)));
        }
    }

    fn clear_and_reuse<H: BuildHasher + Default>() {
        let mut table = SwissTable::<u32, u32, H>::with_capacity(512);

        for i in 0..400 {
            table.insert(i, i * 10);
        }

        table.clear();

        assert_eq!(table.capacity(), 512);

        for i in 0..400 {
            assert_eq!(table.get(&i), None);
        }

        for i in 0..400 {
            table.insert(i, i * 20);
        }

        for i in 0..400 {
            assert_eq!(table.get(&i), Some(&(i * 20)));
        }
    }

    fn large_keys<H: BuildHasher + Default>() {
        let mut table = SwissTable::<[u64; 64], u64, H>::new();

        for i in 0..100 {
            let key = [i; 64];
            let value = i * 10;

            assert_eq!(table.insert(key, value), None);
        }

        for i in 0..100 {
            let key = [i; 64];
            let value = i * 10;

            assert_eq!(table.get(&key), Some(&value));
        }
    }

    fn large_values<H: BuildHasher + Default>() {
        let mut table = SwissTable::<u64, [u64; 64], H>::new();

        for i in 0..100 {
            let key = i;
            let value = [i; 64];

            assert_eq!(table.insert(key, value), None);
        }

        for i in 0..100 {
            let key = i;
            let value = [i; 64];

            assert_eq!(table.get(&key), Some(&value));
        }
    }
}
