use core::{fmt::Display, hash::Hash, ptr};
use forsith_proc::{Deref, DerefMut};
use crate::{
    arena::Arena,
    collections::{
        Map,
        hashmap::{Equivalent, HashMap},
    },
};

pub use forsith_proc::paste;
#[macro_export]
macro_rules! intern_table {
    ($name:ident[$( $( $key:ident : )? $s:literal),+ $(,)?]) => {$crate::interner::paste! {
        struct $name <'i> {
            $(
                [< r # $s >]: $crate::interner::InternedString<'i>,
                $( $key: $crate::interner::InternedString<'i>, )?
            )*
        }

        impl<'i> $name <'i> {
            fn new(int: &mut $crate::interner::StringInterner<'i>) -> Self {
                Self {
                    $(
                        [< r # $s >]: int.interned($s),
                        $( $key: int.interned($s), )?
                    )*
                }
            }
        }
    }};
}

#[derive(Deref, DerefMut, Debug, Clone, Copy)]
pub struct InternedString<'i>(&'i str);

impl PartialEq<Self> for InternedString<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_ptr() == other.0.as_ptr()
    }
}
impl Eq for InternedString<'_> {}

impl Display for InternedString<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl PartialEq<&str> for InternedString<'_> {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<InternedString<'_>> for &str {
    fn eq(&self, other: &InternedString<'_>) -> bool {
        *self == other.0
    }
}

#[derive(Clone, Copy)]
struct PascalStr<'a>(&'a usize);

const L: usize = core::mem::size_of::<usize>();

impl Hash for PascalStr<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl PartialEq for PascalStr<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.as_bytes() == other.as_bytes()
    }
}

impl<'a> Equivalent<PascalStr<'a>> for str {
    fn equivalent(&self, key: &PascalStr<'a>) -> bool {
        self.len() == key.len() && self.as_bytes() == key.as_bytes()
    }
}

impl<'a> PascalStr<'a> {
    const fn as_str(self) -> &'a str {
        unsafe {
            std::str::from_utf8_unchecked(std::slice::from_raw_parts(
                ptr::from_ref(self.0).cast::<u8>().add(L),
                self.len(),
            ))
        }
    }

    #[inline]
    const fn as_bytes(self) -> &'a [u8] {
        unsafe { std::slice::from_raw_parts(ptr::from_ref(self.0).cast::<u8>().add(L), self.len()) }
    }

    #[inline]
    const fn len(self) -> usize {
        *self.0
    }

    #[allow(clippy::cast_ptr_alignment)]
    fn new_in_arena<'b, 'arena>(arena: &'b mut Arena<'arena, u8>, s: &str) -> PascalStr<'arena> {
        let len = s.len();

        let (len_buf, buf) = arena
            .alloc(L + s.len().next_multiple_of(align_of::<usize>()))
            .split_at_mut(L);

        len_buf.copy_from_slice(&len.to_ne_bytes());
        buf[..len].copy_from_slice(s.as_bytes());

        PascalStr::<'arena>(unsafe { &*len_buf.as_ptr().cast::<usize>() })
    }

    const EMPTY: Self = Self(&0);
}

#[derive(Default)]
pub struct StringInterner<'arena> {
    key_map: HashMap<PascalStr<'arena>, ()>,
    arena: Arena<'arena, u8>,
}

impl<'arena> StringInterner<'arena> {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn interned<'a>(&'a mut self, s: &'a str) -> InternedString<'arena> {
        match self.key_map.get_kv(s) {
            Some((str, ())) => InternedString(str.as_str()),
            None => self.intern(s),
        }
    }

    pub fn interned_multiple<'a, const N: usize>(
        &'a mut self,
        strs: [&'a str; N],
    ) -> [InternedString<'arena>; N] {
        let mut interned = [InternedString(""); N];

        for (i, s) in strs.into_iter().enumerate() {
            interned[i] = self.interned(s);
        }

        interned
    }

    fn intern<'a>(&'a mut self, s: &'a str) -> InternedString<'arena> {
        let str = PascalStr::new_in_arena(&mut self.arena, s);

        if self.key_map.growth_left() == 0 {
            self.key_map.insert(PascalStr::EMPTY, ());

            if s.is_empty() {
                return InternedString(PascalStr::EMPTY.as_str());
            }
        }

        self.key_map.insert(str, ());
        InternedString(str.as_str())
    }
}

#[cfg(test)]
mod string_interner_tests {
    use super::*;

    impl<'arena> StringInterner<'arena> {
        fn asserted_interned(&mut self, s: &str) -> InternedString<'arena> {
            let i = self.interned(s);
            assert_eq!(i, s);
            i
        }
    }

    #[test]
    fn empty_hello_inequality() {
        let mut interner = StringInterner::default();

        let i = interner.asserted_interned("");
        let i2 = interner.asserted_interned("hello");
        assert_ne!(i, i2);
    }

    #[test]
    fn hello_equality() {
        let mut interner = StringInterner::default();

        let i = interner.asserted_interned("hello");
        let i2 = interner.asserted_interned("hello");
        assert_eq!(i, i2);
    }

    #[test]
    fn empty_equality() {
        let mut interner = StringInterner::default();

        let i = interner.asserted_interned("");
        let i2 = interner.asserted_interned("");
        assert_eq!(i, i2);
    }

    #[test]
    fn duplicate_interns_are_stable() {
        let mut interner = StringInterner::default();

        let first = interner.interned("hello");
        let second = interner.interned("hello");
        let third = interner.interned("world");

        assert_eq!(first, second);
        assert_ne!(first, third);
        assert_eq!(first, "hello");
        assert_eq!(third, "world");
    }

    #[test]
    fn large_strings_stay_resolved() {
        let mut interner = StringInterner::default();
        let large = "a".repeat(10_000);

        let intr = interner.asserted_interned(&large);
        assert_eq!(*intr, large);
    }

    #[test]
    fn punctuation_and_unicode_are_preserved() {
        let mut interner = StringInterner::default();

        let intr = interner.asserted_interned("Hello, world! 💡");
        assert_eq!(intr, "Hello, world! 💡");

        let duplicate = interner.interned("Hello, world! 💡");
        assert_eq!(duplicate, intr);
    }
}
