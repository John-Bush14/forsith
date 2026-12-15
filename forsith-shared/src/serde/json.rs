use forsith_proc::{Deref, DerefMut};

use super::serialization::{Serialize, Serializer};
use crate::{
    int::Num,
    serde::{
        SerFormat,
        deserialization::{
            Deserialize, DeserializeOptional, Deserializer, MapDeserialize, MapDeserializer,
            OwnedDeserializer, SeqDeserialize,
        },
        serialization::{
            MapSerialize, MapSerializer, OwnedSerializer, SeqSerialize, SeqSerializer,
        },
    },
};
use core::{marker::PhantomData, str::FromStr};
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
        Self::Serializer<W>: Serialize<T> + OwnedSerializer + Serializer<Error = std::io::Error>,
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

    type Arg = W;
}

impl<W: Write> OwnedSerializer for JsonSerializer<W> {
    fn target(&mut self) -> &mut W {
        &mut self.writer
    }
}

impl<W: Write> Serialize<str> for JsonSerializer<W> {
    fn serialize(value: &str, writer: &mut W) -> Result<(), Self::Error> {
        write!(writer, "\"{value}\"")
    }
}

impl<W: Write, N> Serialize<N> for JsonSerializer<W>
where
    N: Num,
    u64: From<N>,
{
    fn serialize(value: &N, writer: &mut W) -> Result<(), Self::Error> {
        write!(writer, "{value}")
    }
}

impl<W: Write> Serialize<bool> for JsonSerializer<W> {
    fn serialize(value: &bool, writer: &mut W) -> Result<(), Self::Error> {
        write!(writer, "{value}")
    }
}

impl<W: Write> Serialize<()> for JsonSerializer<W> {
    fn serialize((): &(), writer: &mut W) -> Result<(), Self::Error> {
        write!(writer, "null")
    }
}

impl<W: Write, T> Serialize<Option<T>> for JsonSerializer<W>
where
    Self: Serialize<T>,
{
    fn serialize(value: &Option<T>, arg: &mut Self::Arg) -> Result<(), Self::Error> {
        match value {
            Some(v) => <Self as Serialize<T>>::serialize(v, arg),
            None => <Self as Serialize<()>>::serialize(&(), arg),
        }
    }
}

#[derive(Deref, DerefMut)]
pub struct JsonSeqSerializer<'b, W: Write>(&'b mut W);

impl<W: Write> SeqSerialize for JsonSerializer<W>
where
    Self: Serializer<Error = std::io::Error, Arg = W>,
    for<'s> JsonSeqSerializer<'s, W>: Serializer<Error = std::io::Error, Arg = W>,
{
    type Seq<'b>
        = JsonSeqSerializer<'b, W>
    where
        <Self::Seq<'b> as SeqSerializer>::ItemSerializer: Serializer<Error = Self::Error>,
        Self: 'b;

    fn serialize_seq(
        _len: Option<usize>,
        writer: &mut W,
    ) -> Result<JsonSeqSerializer<'_, W>, Self::Error> {
        write!(writer, "[").map(|()| JsonSeqSerializer(writer))
    }
}

impl<W: Write> Serializer for JsonSeqSerializer<'_, W> {
    type Error = std::io::Error;

    type Arg = W;
}

impl<W: Write> SeqSerializer for JsonSeqSerializer<'_, W>
where
    JsonSerializer<W>: Serializer<Error = std::io::Error, Arg = W>,
{
    type ItemSerializer = JsonSerializer<W>;

    fn end(self) -> Result<(), <Self::ItemSerializer as Serializer>::Error> {
        write!(self.0, "]")
    }

    fn serialize_item<T: ?Sized>(
        &mut self,
        item: &T,
    ) -> Result<(), <Self::ItemSerializer as Serializer>::Error>
    where
        Self::ItemSerializer: Serialize<T>,
    {
        <Self::ItemSerializer as Serialize<T>>::serialize(item, self.0)?;
        self.0.write_all(b",")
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

pub struct JsonMapSerializer<'b, W: Write>(&'b mut W);

impl<W: Write> Serializer for JsonMapSerializer<'_, W> {
    type Error = std::io::Error;

    type Arg = W;
}

impl<W: Write> OwnedSerializer for JsonMapSerializer<'_, W> {
    fn target(&mut self) -> &mut Self::Arg {
        self.0
    }
}

impl<W: Write> MapSerialize for JsonSerializer<W>
where
    Self: Serializer<Error = std::io::Error, Arg = W>,
{
    type Map<'b>
        = JsonMapSerializer<'b, W>
    where
        Self: 'b;

    fn serialize_map(_len: Option<usize>, writer: &mut W) -> Result<Self::Map<'_>, Self::Error> {
        write!(writer, "{{").map(|()| JsonMapSerializer(writer))
    }
}

impl<W: Write> MapSerializer for JsonMapSerializer<'_, W>
where
    JsonKeySerializer<W>: Serializer<Arg = W, Error = std::io::Error>,
    JsonSerializer<W>: Serializer<Arg = W, Error = std::io::Error>,
{
    type KeySerializer = JsonKeySerializer<W>;

    type ValueSerializer = JsonSerializer<W>;

    fn end(self) -> Result<(), Self::Error> {
        write!(self.0, "}}")
    }

    fn serialize_kv<K: ?Sized, V: ?Sized>(
        key: &K,
        value: &V,
        writer: &mut W,
    ) -> Result<(), Self::Error>
    where
        Self::KeySerializer: Serialize<K, Error = Self::Error>,
        Self::ValueSerializer: Serialize<V, Error = Self::Error>,
    {
        Self::KeySerializer::serialize(key, writer)?;
        writer.write_all(b":")?;
        <Self::ValueSerializer as Serialize<V>>::serialize(value, writer)?;
        writer.write_all(b",")?;

        Ok(())
    }
}

pub struct JsonDeserializer<'a>(&'a str);

impl<'a> Deserializer for JsonDeserializer<'a> {
    type Error = std::io::Error;

    type Arg = &'a str;
}

impl OwnedDeserializer for JsonDeserializer<'_> {
    fn arg(&mut self) -> &mut Self::Arg {
        &mut self.0
    }
}

impl<'a> JsonDeserializer<'a> {
    #[must_use]
    pub const fn new(input: &'a str) -> Self {
        Self(input)
    }

    fn skip_whitespace(arg: &mut &'a str) {
        while let Some(c) = arg.chars().next() {
            if c.is_whitespace() {
                *arg = &arg[c.len_utf8()..];
            } else {
                break;
            }
        }
    }
}

impl<'a> Deserialize<&'a str> for JsonDeserializer<'a> {
    fn deserialize(arg: &mut Self::Arg) -> Result<&'a str, Self::Error> {
        Self::skip_whitespace(arg);

        if !arg.starts_with('"') {
            return Err(std::io::Error::other("Expected starting quote for string"));
        }

        let end = arg[1..]
            .find('"')
            .ok_or_else(|| std::io::Error::other("No ending quote found"))?
            + 1;

        let result = &arg[1..end];
        *arg = &arg[end + 1..];
        Ok(result)
    }
}

impl<'a> Deserialize<bool> for JsonDeserializer<'a> {
    fn deserialize(arg: &mut Self::Arg) -> Result<bool, Self::Error> {
        Self::skip_whitespace(arg);

        if arg.starts_with("true") {
            *arg = &arg[4..];
            Ok(true)
        } else if arg.starts_with("false") {
            *arg = &arg[5..];
            Ok(false)
        } else {
            Err(std::io::Error::other(
                "Expected 'true' or 'false' for boolean",
            ))
        }
    }
}

impl<'a> Deserialize<()> for JsonDeserializer<'a> {
    fn deserialize(arg: &mut Self::Arg) -> Result<(), Self::Error> {
        Self::skip_whitespace(arg);

        if arg.starts_with("null") {
            *arg = &arg[4..];
            Ok(())
        } else {
            Err(std::io::Error::other("Expected 'null' for unit"))
        }
    }
}

impl<'a, T> Deserialize<Option<T>> for JsonDeserializer<'a>
where
    Self: Deserialize<T> + Deserializer<Error = std::io::Error, Arg = &'a str>,
{
    fn deserialize(arg: &mut Self::Arg) -> Result<Option<T>, Self::Error> {
        Self::skip_whitespace(arg);

        if arg.starts_with("null") {
            *arg = &arg[4..];
            Ok(None)
        } else {
            let value = <Self as Deserialize<T>>::deserialize(arg)?;
            Ok(Some(value))
        }
    }
}

impl<N> Deserialize<N> for JsonDeserializer<'_>
where
    N: FromStr + Num,
{
    fn deserialize(arg: &mut Self::Arg) -> Result<N, Self::Error> {
        Self::skip_whitespace(arg);

        let end = arg.find(|c: char| !c.is_ascii_digit()).unwrap_or(arg.len());

        if end == 0 {
            return Err(std::io::Error::other("Expected a number"));
        }

        let number_str = &arg[..end];
        let number = number_str
            .parse::<N>()
            .map_err(|_| std::io::Error::other("Failed to parse number"))?;

        *arg = &arg[end..];
        Ok(number)
    }
}

impl SeqDeserialize for JsonDeserializer<'_> {
    type Seq<'b>
        = JsonSeqDeserializer<'b>
    where
        Self: 'b;

    fn deserialize_seq(arg: &mut Self::Arg) -> Result<(Self::Seq<'_>, Option<usize>), Self::Error> {
        Self::skip_whitespace(arg);

        if !arg.starts_with('[') {
            return Err(std::io::Error::other(
                "Expected starting bracket for sequence",
            ));
        }

        *arg = &arg[1..];
        Ok((JsonSeqDeserializer(arg), None))
    }
}

pub struct JsonSeqDeserializer<'a>(&'a str);

impl OwnedDeserializer for JsonSeqDeserializer<'_> {
    fn arg(&mut self) -> &mut Self::Arg {
        &mut self.0
    }
}

impl<'a> Deserializer for JsonSeqDeserializer<'a> {
    type Error = std::io::Error;

    type Arg = &'a str;
}

impl<'a, T> DeserializeOptional<T> for JsonSeqDeserializer<'a>
where
    JsonDeserializer<'a>: Deserialize<T> + Deserializer<Error = std::io::Error, Arg = &'a str>,
{
    fn deserialize_opt(arg: &mut Self::Arg) -> Result<Option<T>, Self::Error> {
        if arg.starts_with(']') {
            *arg = &arg[1..];
            return Ok(None);
        }

        let res = JsonDeserializer(arg).deserialize().map(Some);

        JsonDeserializer::skip_whitespace(arg);
        if arg.starts_with(',') {
            *arg = &arg[1..];
        }

        res
    }
}

impl MapDeserialize for JsonDeserializer<'_> {
    type Map<'b>
        = JsonMapDeserializer<'b>
    where
        Self: 'b;

    fn deserialize_map(arg: &mut Self::Arg) -> Result<(Self::Map<'_>, Option<usize>), Self::Error> {
        Self::skip_whitespace(arg);

        if !arg.starts_with('{') {
            return Err(std::io::Error::other("Expected starting brace for map"));
        }

        *arg = &arg[1..];
        Ok((JsonMapDeserializer(arg), None))
    }
}

#[allow(dead_code)]
pub struct JsonMapDeserializer<'a>(&'a str);

impl<'a> Deserializer for JsonMapDeserializer<'a> {
    type Error = std::io::Error;

    type Arg = &'a str;
}

impl<'a> MapDeserializer for JsonMapDeserializer<'a>
where
    JsonDeserializer<'a>: Deserializer<Error = std::io::Error, Arg = &'a str>,
    JsonKeyDeserializer<'a>: Deserializer<Error = std::io::Error, Arg = &'a str>,
{
    type KeyDeserializer = JsonKeyDeserializer<'a>;

    type ValueDeserializer = JsonDeserializer<'a>;

    fn deserialize_kv<K, V>(arg: &mut Self::Arg) -> Result<Option<(K, V)>, Self::Error>
    where
        Self::KeyDeserializer: Deserialize<K>,
        Self::ValueDeserializer: Deserialize<V>,
    {
        if arg.starts_with('}') {
            *arg = &arg[1..];
            return Ok(None);
        }

        let key = JsonKeyDeserializer(arg).deserialize()?;
        JsonDeserializer::skip_whitespace(arg);

        if !arg.starts_with(':') {
            return Err(std::io::Error::other("Expected colon after key in map"));
        }
        *arg = &arg[1..];

        let value = JsonDeserializer(arg).deserialize()?;

        JsonDeserializer::skip_whitespace(arg);
        if arg.starts_with(',') {
            *arg = &arg[1..];
        }

        Ok(Some((key, value)))
    }
}

pub struct JsonKeyDeserializer<'a>(&'a str);

impl<'a> Deserializer for JsonKeyDeserializer<'a> {
    type Error = std::io::Error;

    type Arg = &'a str;
}

impl OwnedDeserializer for JsonKeyDeserializer<'_> {
    fn arg(&mut self) -> &mut Self::Arg {
        &mut self.0
    }
}

impl<'a> Deserialize<&'a str> for JsonKeyDeserializer<'a> {
    fn deserialize(arg: &mut Self::Arg) -> Result<&'a str, Self::Error> {
        JsonDeserializer(arg).deserialize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{deserialize_tests, serialize_tests};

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

    deserialize_tests! {
        JsonDeserializer {
            test_deserialize_string: "\"Hello, world!\"" => "Hello, world!".to_string(),
            test_deserialize_u64: "42" => 42u64,
            test_deserialize_bool_true: "true" => true,
            test_deserialize_bool_false: "false" => false,
            test_deserialize_unit: "null" => (),
            test_deserialize_option_some: "42" => Some(42u64),
            test_deserialize_option_none: "null" => None::<u64>,
        }
    }

    #[test]
    fn test_serialize_map() {
        let entries = [("hello".to_string(), 42u64)];
        let mut output = Vec::new();

        {
            let mut serializer = JsonSerializer::new(&mut output);
            serializer
                .serialize_iter_map(
                    entries.iter().map(|(key, value)| (key, value)),
                    Some(entries.len()),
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
