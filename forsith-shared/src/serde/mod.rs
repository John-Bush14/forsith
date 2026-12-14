use std::io::Write;

use crate::serde::serialization::{Serialize, Serializer};

pub mod serialization;
pub mod deserialization;

pub mod json;

pub trait SerFormat {
    type Serializer<W: Write>: Serializer<Error = Self::Error>;

    type Error;

    fn serialize<T: ?Sized, W: Write>(value: &T, writer: W) -> Result<(), Self::Error>
    where
        Self::Serializer<W>: Serialize<T> + Serializer<Error = Self::Error>;

    fn serialize_to_vec<T: ?Sized>(value: &T) -> Result<Vec<u8>, Self::Error>
    where
        Self::Serializer<Vec<u8>>: Serialize<T>;
}

#[macro_export]
macro_rules! serialize_tests {
    ($format:ty {
        $($name:ident: $value:expr => $expected:expr,)*
    }) => {
        $(
            #[test]
            fn $name() {
                let expected = $expected;
                let serialized = <$format>::serialize_to_vec($value).unwrap();
                assert_eq!(serialized, expected);
            }
        )*
    };
}

#[macro_export]
macro_rules! deserialize_tests {
    ($format:ty {
        $($name:ident: $value:expr => $expected:expr,)*
    }) => {
        $(
            #[test]
            fn $name() {
                let mut expected = $expected;
                let mut deserialized = <$format>::new($value).deserialize().unwrap();

                core::mem::swap(&mut deserialized, &mut expected);
                core::mem::swap(&mut deserialized, &mut expected);

                assert_eq!(deserialized, expected);
            }
        )*
    };
}
