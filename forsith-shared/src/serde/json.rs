use forsith_proc::{Deref, DerefMut};

use super::serialization::{Serialize, Serializer};
use crate::{
    int::Num,
    serde::{
        SerFormat,
        serialization::{
            MapSerialize, MapSerializer, SeqSerialize, SeqSerializer,
        },
    },
};
use std::io::Write;

pub struct JsonSerializer<'a, W: Write + 'a> {
    writer: W,
    phantom: core::marker::PhantomData<&'a ()>,
}

impl<'a, W: Write + 'a> JsonSerializer<'a, W> {
    pub const fn new(writer: W) -> JsonSerializer<'a, W> {
        Self {
            writer,
            phantom: core::marker::PhantomData,
        }
    }
}

pub struct JsonFormat;

impl SerFormat for JsonFormat {
    type Serializer<'a, W: Write + 'a> = JsonSerializer<'a, W>;

    type Error = std::io::Error;

    fn serialize<'a, T: ?Sized, W: Write + 'a>(value: &T, writer: W) -> Result<(), Self::Error>
    where
        Self::Serializer<'a, W>: Serialize<T> + Serializer<Error = std::io::Error>,
    {
        let mut serializer = JsonSerializer::new(writer);
        serializer.serialize(value)
    }
}

impl<W: Write> Serializer for JsonSerializer<'_, W> {
    type Error = std::io::Error;
}

impl<W: Write> Serialize<str> for JsonSerializer<'_, W> {
    fn serialize(&mut self, value: &str) -> Result<(), Self::Error> {
        write!(self.writer, "\"{value}\"")
    }
}

impl<W: Write, N: Num> Serialize<N> for JsonSerializer<'_, W>
where
    u64: From<N>,
{
    fn serialize(&mut self, value: &N) -> Result<(), Self::Error> {
        write!(self.writer, "{value}")
    }
}

impl<W: Write> Serialize<bool> for JsonSerializer<'_, W> {
    fn serialize(&mut self, value: &bool) -> Result<(), Self::Error> {
        write!(self.writer, "{value}")
    }
}

impl<W: Write> Serialize<()> for JsonSerializer<'_, W> {
    fn serialize(&mut self, _value: &()) -> Result<(), Self::Error> {
        write!(self.writer, "null")
    }
}

impl<W: Write, T> Serialize<Option<T>> for JsonSerializer<'_, W>
where
    Self: Serialize<T>,
{
    fn serialize(&mut self, value: &Option<T>) -> Result<(), Self::Error> {
        match value {
            Some(v) => self.serialize(v),
            None => <Self as Serialize<()>>::serialize(self, &()),
        }
    }
}

#[derive(Deref, DerefMut)]
struct JsonSeqSerializer<'b, 'a, W: Write + 'a>(&'b mut JsonSerializer<'a, W>);

impl<'a, W: Write + 'a> SeqSerialize for JsonSerializer<'a, W>
where
    Self: Serializer<Error = std::io::Error>,
{
    type Seq<'b> = JsonSeqSerializer<'b, 'a, W>
    where
        Self: 'b;

    fn serialize_seq(&mut self, _len: Option<usize>) -> Result<Self::Seq<'_>, Self::Error> {
        write!(self.writer, "[").map(|()| JsonSeqSerializer(self))
    }
}

impl<W: Write> SeqSerializer for JsonSeqSerializer<'_, '_, W> {
    fn end(mut self) -> Result<(), Self::Error> {
        write!(self.writer, "]")
    }
}

impl<'b, 'a, W: Write + 'a> Serializer for JsonSeqSerializer<'b, 'a, W> {
    type Error = std::io::Error;
}

impl<'b, 'a, W: Write + 'a, T> Serialize<T> for JsonSeqSerializer<'b, 'a, W>
where
    Self: Serializer<Error = std::io::Error>,
    JsonSerializer<'a, W>: Serialize<T> + Serializer<Error = std::io::Error>,
{
    fn serialize(&mut self, value: &T) -> Result<(), Self::Error> {
        self.0.serialize(value)?;
        self.0.writer.write_all(b",")
    }
}

pub struct JsonKeySerializer<'b, 'a, W: Write + 'a>(&'b mut JsonSerializer<'a, W>);

impl<'b, 'a, W: Write + 'a> Serializer for JsonKeySerializer<'b, 'a, W> {
    type Error = std::io::Error;
}

impl<'b, 'a, W: Write + 'a> Serialize<str> for JsonKeySerializer<'b, 'a, W> {
    fn serialize(&mut self, value: &str) -> Result<(), Self::Error> {
        self.0.serialize(value)
    }
}

impl<'a, W: Write + 'a> MapSerialize for JsonSerializer<'a, W>
where
    Self: Serializer<Error = std::io::Error>,
{
    type Map<'b> = &'b mut JsonSerializer<'a, W>
    where
        Self: 'b;

    fn serialize_map(&mut self, _len: Option<usize>) -> Result<Self::Map<'_>, Self::Error> {
        write!(self.writer, "{{").map(|()| self)
    }
}

impl<'a, W: Write> MapSerializer for &'a mut JsonSerializer<'a, W> {
    type KeySerializer<'b> = JsonKeySerializer<'b, 'a, W>
    where
        Self: 'b;

    type ValueSerializer<'b> = JsonSerializer<'b, W>
    where
        Self: 'b;

    type Error = std::io::Error;

    fn end(self) -> Result<(), Self::Error> {
        write!(self.writer, "}}")
    }

    fn serialize_kv<'c, K: ?Sized, V: ?Sized>(&'c mut self, key: &K, value: &V) -> Result<&mut Self, Self::Error>
    where
        for<'b> JsonKeySerializer<'b, 'a, W>: Serialize<K> + Serializer<Error = Self::Error>,
        for<'b> JsonSerializer<'b, W>: Serialize<V> + Serializer<Error = Self::Error>,
    {
        JsonKeySerializer(self).serialize(key)?;
        write!(self.writer, ":")?;
        self.serialize(value)?;
        write!(self.writer, ",")?;

        Ok(self)
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serialize_tests;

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
            MapSerialize::serialize_iter(
                &mut serializer,
                entries.iter().map(|(key, value)| (key, value)),
                Some(entries.len()),
            )
            .unwrap();
        }

        assert_eq!(output, b"{\"hello\":42,}");
    }
}
