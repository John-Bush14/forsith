pub trait Serializer {
    type Error;

    type Arg;
}

pub trait OwnedSerializer: Serializer {
    fn target(&mut self) -> &mut Self::Arg;
}

pub trait Serialize<T: ?Sized>: Serializer {
    fn serialize<'a>(value: &T, target: &'a mut Self::Arg) -> Result<(), Self::Error>;
}

pub trait SerializeOwned<T: ?Sized>: OwnedSerializer + Serialize<T> {
    fn serialize(&mut self, value: &T) -> Result<(), Self::Error>;
}

impl<S, T: ?Sized> SerializeOwned<T> for S
where
    S: Serialize<T> + OwnedSerializer,
{
    fn serialize(&mut self, value: &T) -> Result<(), Self::Error> {
        Self::serialize(value, self.target())
    }
}

pub trait SeqSerialize: Serializer
{
    type Seq<'a>: SeqSerializer + Serializer<Error = Self::Error>
    where
        Self: 'a;

    fn serialize_seq<'a>(len: Option<usize>, arg: &'a mut Self::Arg) -> Result<Self::Seq<'_>, Self::Error>;

    fn serialize_iter<'c, 'a, I, T>(
        iter: I,
        len: Option<usize>,
        arg: &mut Self::Arg,
    ) -> Result<(), Self::Error>
    where
        for<'s> Self::Seq<'s>: OwnedSerializer,
        T: 'a,
        I: IntoIterator<Item = &'a T>,
        for<'s> Self::Seq<'s>: Sized + Serialize<T>,
    {
        let mut seq = Self::serialize_seq(len, arg)?;
        for item in iter {
            seq.serialize(item)?;
        }
        seq.end()?;
        Ok(())
    }
}

pub trait SeqSerializeOwned: SeqSerialize + OwnedSerializer {
    fn serialize_seq<'a>(&mut self, len: Option<usize>) -> Result<Self::Seq<'_>, Self::Error>
    where
        Self: 'a,
    {
        <Self as SeqSerialize>::serialize_seq(len, self.target())
    }

    fn serialize_iter<'c, 'a, I, T>(
        &mut self,
        iter: I,
        len: Option<usize>,
    ) -> Result<(), Self::Error>
    where
        for<'s> Self::Seq<'s>: OwnedSerializer,
        T: 'a + ?Sized,
        I: IntoIterator<Item = &'a T>,
        for<'s> Self::Seq<'s>: Sized + Serialize<T>,
    {
        let mut seq = <Self as SeqSerialize>::serialize_seq(len, self.target())?;
        for item in iter {
            seq.serialize(item)?;
        }
        seq.end()?;
        Ok(())
    }
}

impl<S> SeqSerializeOwned for S
where
    S: SeqSerialize + OwnedSerializer,
{}

pub trait SeqSerializer: Serializer {
    fn end(self) -> Result<(), Self::Error>;
}

pub trait MapSerialize: Serializer {
    type Map<'a>: MapSerializer<Error = Self::Error>
    where
        Self: 'a;

    fn serialize_map(len: Option<usize>, arg: &mut Self::Arg) -> Result<Self::Map<'_>, Self::Error>;

    fn serialize_iter_map<'c, 'b, 'a, I, K: 'a + ?Sized, V: 'a + ?Sized>(
        iter: I,
        len: Option<usize>,
        arg: &'c mut Self::Arg,
    ) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = (&'a K, &'a V)>,
        Self: 'b,
        'c: 'b,
        Self::Map<'b>: MapSerializer<Error = Self::Error> + OwnedMapSerializer,
        <Self::Map<'b> as MapSerializer>::KeySerializer: Serialize<K, Error = Self::Error>,
        <Self::Map<'b> as MapSerializer>::ValueSerializer: Serialize<V, Error = Self::Error>,
    {
        let mut map = Self::serialize_map(len, arg)?;
        for (k, v) in iter {
            map.serialize_kv(k, v)?;
        }
        map.end()?;
        Ok(())
    }
}

pub trait MapSerializeOwned: MapSerialize + OwnedSerializer {
    fn serialize_map(&mut self, len: Option<usize>) -> Result<Self::Map<'_>, Self::Error>
    {
        <Self as MapSerialize>::serialize_map(len, self.target())
    }

    fn serialize_iter_map<'c, 'b, 'a, I, K: 'a + ?Sized, V: 'a + ?Sized>(
        &'c mut self,
        iter: I,
        len: Option<usize>,
    ) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = (&'a K, &'a V)>,
        Self: 'b,
        'c: 'b,
        Self::Map<'b>: MapSerializer<Error = Self::Error> + OwnedMapSerializer,
        <Self::Map<'b> as MapSerializer>::KeySerializer: Serialize<K, Error = Self::Error>,
        <Self::Map<'b> as MapSerializer>::ValueSerializer: Serialize<V, Error = Self::Error>,
    {
        let mut map = <Self as MapSerialize>::serialize_map(len, self.target())?;
        for (k, v) in iter {
            map.serialize_kv(k, v)?;
        }
        map.end()?;
        Ok(())
    }
}

impl<S> MapSerializeOwned for S
where
    S: MapSerialize + OwnedSerializer,
{}

pub trait MapSerializer: Serializer {
    type KeySerializer: Serializer<Error = Self::Error>;

    type ValueSerializer: Serializer<Error = Self::Error>;

    fn end(self) -> Result<(), Self::Error>;

    fn serialize_kv<'a, K: ?Sized, V: ?Sized>(
        key: &K,
        value: &V,
        arg: &'a mut Self::Arg,
    ) -> Result<(), Self::Error>
    where
        Self::KeySerializer: Serialize<K, Error = Self::Error>,
        Self::ValueSerializer: Serialize<V, Error = Self::Error>;
}

pub trait OwnedMapSerializer: MapSerializer + OwnedSerializer {
    fn serialize_kv<K: ?Sized, V: ?Sized>(&mut self, key: &K, value: &V) -> Result<(), Self::Error>
    where
        Self::KeySerializer: Serialize<K, Error = Self::Error>,
        Self::ValueSerializer: Serialize<V, Error = Self::Error>,
    {
        <Self as MapSerializer>::serialize_kv(key, value, self.target())
    }
}

impl<S> OwnedMapSerializer for S
where
    S: MapSerializer + OwnedSerializer,
{}

impl<S, T> Serialize<[T]> for S
where
    S: SeqSerialize,
    for<'a> <S as SeqSerialize>::Seq<'a>: SerializeOwned<T>,
{
    fn serialize(slice: &[T], arg: &mut Self::Arg) -> Result<(), Self::Error> {
        Self::serialize_iter(slice, Some(slice.len()), arg)
    }
}

impl<S, T> Serialize<Vec<T>> for S
where
    S: Serialize<[T]>,
{
    fn serialize(vec: &Vec<T>, arg: &mut Self::Arg) -> Result<(), Self::Error> {
        Self::serialize(vec.as_slice(), arg)
    }
}

impl<S> Serialize<String> for S
where
    S: Serialize<str>,
{
    fn serialize(value: &String, arg: &mut Self::Arg) -> Result<(), Self::Error> {
        Self::serialize(value.as_str(), arg)
    }
}
