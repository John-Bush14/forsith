use forsith_proc::{Deref, DerefMut};

use super::serialization::{Serialize, Serializer};
use crate::{
    int::Num,
    serde::{
        SerFormat,
        serialization::{
            MapSerialize, MapSerializer, OwnedSerializer, SeqSerialize, SeqSerializer,
            SerializeOwned,
        },
    },
};
use core::marker::PhantomData;
use std::io::Write;

pub struct JsonSerializer<W: Write> {
    writer: W,
}

impl<W: Write> JsonSerializer<W> {
    pub const fn new(writer: W) -> Self {
        Self { writer }
    }
}

pub struct JsonFormat;

impl SerFormat for JsonFormat {
    type Serializer<W: Write> = JsonSerializer<W>;

    type Error = std::io::Error;

    fn serialize<T: ?Sized, W: Write>(value: &T, writer: W) -> Result<(), Self::Error>
    where
        Self::Serializer<W>: SerializeOwned<T> + Serializer<Error = std::io::Error>,
    {
        let mut serializer = JsonSerializer::new(writer);
        serializer.serialize(value)
    }

    fn serialize_to_vec<T: ?Sized>(value: &T) -> Result<Vec<u8>, Self::Error>
    where
        Self::Serializer<Vec<u8>>: Serialize<T>,
    {
        let mut serializer = JsonSerializer::new(Vec::new());
        serializer.serialize(value)?;
        Ok(serializer.writer)
    }
}

impl<W: Write> Serializer for JsonSerializer<W> {
    type Error = std::io::Error;

    type Arg = Self;
}

impl<W: Write> OwnedSerializer for JsonSerializer<W> {
    fn target(&mut self) -> &mut Self {
        self
    }
}

impl<W: Write> Serialize<str> for JsonSerializer<W> {
    fn serialize(value: &str, self_: &mut Self) -> Result<(), Self::Error> {
        write!(self_.writer, "\"{value}\"")
    }
}

impl<W: Write, N: Num> Serialize<N> for JsonSerializer<W>
where
    u64: From<N>,
{
    fn serialize(value: &N, self_: &mut Self) -> Result<(), Self::Error> {
        write!(self_.writer, "{value}")
    }
}

impl<W: Write> Serialize<bool> for JsonSerializer<W> {
    fn serialize(value: &bool, self_: &mut Self) -> Result<(), Self::Error> {
        write!(self_.writer, "{value}")
    }
}

impl<W: Write> Serialize<()> for JsonSerializer<W> {
    fn serialize((): &(), self_: &mut Self) -> Result<(), Self::Error> {
        write!(self_.writer, "null")
    }
}

impl<W: Write, T> Serialize<Option<T>> for JsonSerializer<W>
where
    Self: Serialize<T>,
{
    fn serialize(value: &Option<T>, self_: &mut Self::Arg) -> Result<(), Self::Error> {
        match value {
            Some(v) => <Self as Serialize<T>>::serialize(v, self_),
            None => <Self as Serialize<()>>::serialize(&(), self_),
        }
    }
}

#[derive(Deref, DerefMut)]
pub struct JsonSeqSerializer<'b, W: Write>(&'b mut JsonSerializer<W>);

impl<W: Write> SeqSerialize for JsonSerializer<W>
where
    Self: Serializer<Error = std::io::Error, Arg = Self>,
{
    type Seq<'b>
        = JsonSeqSerializer<'b, W>
    where
        Self: 'b;

    fn serialize_seq(_len: Option<usize>, self_: &mut Self) -> Result<Self::Seq<'_>, Self::Error> {
        write!(self_.writer, "[").map(|()| JsonSeqSerializer(self_))
    }
}

impl<W: Write> SeqSerializer for JsonSeqSerializer<'_, W> {
    fn end(mut self) -> Result<(), Self::Error> {
        write!(self.writer, "]")
    }
}

impl<W: Write> Serializer for JsonSeqSerializer<'_, W> {
    type Error = std::io::Error;

    type Arg = JsonSerializer<W>;
}

impl<W: Write> OwnedSerializer for JsonSeqSerializer<'_, W> {
    fn target(&mut self) -> &mut Self::Arg {
        self.0
    }
}

impl<W: Write, T> Serialize<T> for JsonSeqSerializer<'_, W>
where
    Self: Serializer<Error = std::io::Error, Arg = JsonSerializer<W>>,
    JsonSerializer<W>: Serialize<T> + Serializer<Error = std::io::Error>,
{
    fn serialize(value: &T, self_: &mut JsonSerializer<W>) -> Result<(), Self::Error> {
        self_.serialize(value)?;
        self_.writer.write_all(b",")
    }
}

pub struct JsonKeySerializer<W: Write>(PhantomData<W>);

impl<W: Write> Serializer for JsonKeySerializer<W> {
    type Error = std::io::Error;

    type Arg = W;
}

impl<W: Write> Serialize<str> for JsonKeySerializer<W> {
    fn serialize(value: &str, writer: &mut W) -> Result<(), Self::Error> {
        JsonSerializer { writer }.serialize(value)
    }
}

pub struct JsonMapSerializer<'b, W: Write> {
    serializer: &'b mut JsonSerializer<W>,
}

impl<W: Write> Serializer for JsonMapSerializer<'_, W> {
    type Error = std::io::Error;

    type Arg = JsonSerializer<W>;
}

impl<W: Write> OwnedSerializer for JsonMapSerializer<'_, W> {
    fn target(&mut self) -> &mut Self::Arg {
        self.serializer
    }
}

impl<W: Write> MapSerialize for JsonSerializer<W>
where
    Self: Serializer<Error = std::io::Error, Arg = Self>,
{
    type Map<'b>
        = JsonMapSerializer<'b, W>
    where
        Self: 'b;

    fn serialize_map(_len: Option<usize>, self_: &mut Self) -> Result<Self::Map<'_>, Self::Error> {
        write!(self_.writer, "{{").map(|()| JsonMapSerializer { serializer: self_ })
    }
}

impl<W: Write> MapSerializer for JsonMapSerializer<'_, W>
where
    JsonKeySerializer<W>: Serializer<Arg = W, Error = std::io::Error>,
{
    type KeySerializer = JsonKeySerializer<W>;

    type ValueSerializer = JsonSerializer<W>;

    fn end(self) -> Result<(), Self::Error> {
        write!(self.serializer.writer, "}}")
    }

    fn serialize_kv<K: ?Sized, V: ?Sized>(
        key: &K,
        value: &V,
        self_: &mut Self::Arg,
    ) -> Result<(), Self::Error>
    where
        Self::KeySerializer: Serialize<K, Error = Self::Error>,
        Self::ValueSerializer: Serialize<V, Error = Self::Error>,
    {
        JsonKeySerializer::serialize(key, &mut self_.writer)?;
        self_.writer.write_all(b":")?;
        self_.serialize(value)?;
        self_.writer.write_all(b",")?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{serde::serialization::MapSerializeOwned, serialize_tests};

    serialize_tests! {
        JsonFormat {
            test_serialize_string: &"Hello, world!".to_string() => b"\"Hello, world!\"".to_vec(),
            test_serialize_u64: &42u64 => b"42".to_vec(),
            test_serialize_bool_true: &true => b"true".to_vec(),
            test_serialize_bool_false: &false => b"false".to_vec(),
            test_serialize_unit: &() => b"null".to_vec(),
            test_serialize_option_some: &Some(42u64) => b"42".to_vec(),
            test_serialize_option_none: &None::<u64> => b"null".to_vec(),
            test_serialize_seq: vec![1u64, 2, 3].as_slice() => b"[1,2,3,]".to_vec(),
        }
    }

    #[test]
    fn test_serialize_map() {
        let entries = [("hello".to_string(), 42u64)];
        let mut output = Vec::new();

        {
            let mut serializer = JsonSerializer::new(&mut output);
            <JsonSerializer<_> as MapSerialize>::serialize_iter_map(
                entries.iter().map(|(key, value)| (key, value)),
                Some(entries.len()),
                &mut serializer,
            )
            .unwrap();
        }

        assert_eq!(output, b"{\"hello\":42,}");
    }

    #[test]
    fn test_serialize_map_with_str_key() {
        let entries = [("hello", 42u64)];
        let mut output = Vec::new();

        {
            let mut serializer = JsonSerializer::new(&mut output);
            serializer
                .serialize_iter_map(
                    entries.iter().map(|(key, value)| (*key, value)),
                    Some(entries.len()),
                )
                .unwrap();
        }

        assert_eq!(output, b"{\"hello\":42,}");
    }
}
