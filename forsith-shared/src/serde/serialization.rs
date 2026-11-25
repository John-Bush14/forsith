pub trait Serializer {
    type Error;
}

pub trait Serialize<T: ?Sized>: Serializer {
    fn serialize(&mut self, value: &T) -> Result<(), Self::Error>;
}

pub trait SeqSerialize: Serializer {
    type Seq<'a>: SeqSerializer + Serializer<Error = Self::Error>
    where
        Self: 'a;

    fn serialize_seq(&mut self, len: Option<usize>) -> Result<Self::Seq<'_>, Self::Error>;

    fn serialize_iter<'b, 'a, I, T>(
        &'b mut self,
        iter: I,
        len: Option<usize>,
    ) -> Result<(), Self::Error>
    where
        T: 'a,
        I: IntoIterator<Item = &'a T>,
        for<'s> Self::Seq<'s>: Sized + Serialize<T>,
    {
        let mut seq = self.serialize_seq(len)?;
        for item in iter {
            seq.serialize(item)?;
        }
        seq.end();
        Ok(())
    }
}

pub trait SeqSerializer: Serializer {
    fn end(self) -> Result<(), Self::Error>;
}

pub trait MapSerialize: Serializer {
    type Map<'a>: MapSerializer<Error = Self::Error>
    where
        Self: 'a;

    fn serialize_map(&mut self, len: Option<usize>) -> Result<Self::Map<'_>, Self::Error>;

    fn serialize_iter<'b, 'a, I, K: 'a + ?Sized, V: 'a + ?Sized>(
        &'b mut self,
        iter: I,
        len: Option<usize>,
    ) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = (&'a K, &'a V)>,
        Self: Sized,
        for<'k> <Self::Map<'b> as MapSerializer>::KeySerializer<'k>: Serialize<K>,
        for<'v> <Self::Map<'b> as MapSerializer>::ValueSerializer<'v>: Serialize<V>,
    {
        let mut map = self.serialize_map(len)?;
        for (k, v) in iter {
            map.serialize_kv(k, v)?;
        }
        map.end();
        Ok(())
    }
}

pub trait MapSerializer {
    type KeySerializer<'a>: Serializer<Error = Self::Error>
    where
        Self: 'a;

    type ValueSerializer<'a>: Serializer<Error = Self::Error>
    where
        Self: 'a;

    type Error;

    fn end(self) -> Result<(), Self::Error>;

    fn serialize_kv<K: ?Sized, V: ?Sized>(&mut self, key: &K, value: &V) -> Result<&mut Self, Self::Error>
    where
        for<'a> Self::ValueSerializer<'a>: Serialize<V> + Serializer<Error = Self::Error>,
        for<'a> Self::KeySerializer<'a>: Serialize<K> + Serializer<Error = Self::Error>;
}

impl<S, T> Serialize<[T]> for S
where
    S: SeqSerialize,
    for<'a> <S as SeqSerialize>::Seq<'a>: Serialize<T>,
{
    fn serialize(&mut self, slice: &[T]) -> Result<(), Self::Error> {
        self.serialize_iter(slice, Some(slice.len()))
    }
}

impl<S, T> Serialize<Vec<T>> for S
where
    S: Serialize<[T]>,
{
    fn serialize(&mut self, vec: &Vec<T>) -> Result<(), Self::Error> {
        self.serialize(vec.as_slice())
    }
}

impl<S> Serialize<String> for S
where
    S: Serialize<str>,
{
    fn serialize(&mut self, value: &String) -> Result<(), Self::Error> {
        self.serialize(value.as_str())
    }
}
