use core::marker::PhantomData;

use crate::int::{ArithmeticOperations, BitOperations, Int, UInt};

#[repr(transparent)]
#[derive(Debug, Clone, Default)]
pub struct Bitflags<S: BitStorage, F: BitFlag>(S, PhantomData<F>)
where
    F::MinimumStorage: Into<S>;

impl<S: BitStorage, F: BitFlag> Bitflags<S, F>
where
    F::MinimumStorage: Into<S>,
{
    #[must_use]
    pub fn empty() -> Self {
        Self(S::default(), PhantomData)
    }

    #[must_use]
    pub fn get(&self, flag: &F) -> bool {
        self.0.get(flag.flag().into())
    }

    pub fn set(&mut self, flag: &F) {
        self.0.set(flag.flag().into());
    }

    pub fn unset(&mut self, flag: &F) {
        self.0.unset(flag.flag().into());
    }

    pub const fn storage(&self) -> S {
        self.0
    }

    pub const fn from_storage(storage: S) -> Self {
        Self(storage, PhantomData)
    }
}

pub trait BitStorage: Default + Copy {
    fn get(&self, flag: Self) -> bool;

    fn set(&mut self, flag: Self);

    fn unset(&mut self, flag: Self);
}

pub trait BitFlag {
    type MinimumStorage: BitStorage;

    fn flag(&self) -> Self::MinimumStorage;
}

impl<I: UInt + Int> BitStorage for I {
    fn get(&self, flag: Self) -> bool {
        *self & flag == flag
    }

    fn set(&mut self, flag: Self) {
        *self |= flag;
    }

    fn unset(&mut self, flag: Self) {
        *self &= !flag;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum TestFlag {
        A,
        B,
        C,
    }

    impl BitFlag for TestFlag {
        type MinimumStorage = u8;

        fn flag(&self) -> <Self as BitFlag>::MinimumStorage {
            match self {
                Self::A => 1,
                Self::B => 2,
                Self::C => 3,
            }
        }
    }

    #[test]
    fn bitflags_set_unset_get() {
        let mut flags = Bitflags::<u32, TestFlag>::empty();

        flags.set(&TestFlag::A);
        flags.set(&TestFlag::B);

        assert!(flags.get(&TestFlag::A));
        assert!(flags.get(&TestFlag::B));
        assert!(flags.get(&TestFlag::C));

        flags.unset(&TestFlag::A);

        assert!(!flags.get(&TestFlag::A));
        assert!(flags.get(&TestFlag::B));
        assert!(!flags.get(&TestFlag::C));

        flags.unset(&TestFlag::B);

        assert!(!flags.get(&TestFlag::A));
        assert!(!flags.get(&TestFlag::B));
        assert!(!flags.get(&TestFlag::C));

        flags.set(&TestFlag::C);

        assert!(flags.get(&TestFlag::A));
        assert!(flags.get(&TestFlag::B));
        assert!(flags.get(&TestFlag::C));
    }
}
