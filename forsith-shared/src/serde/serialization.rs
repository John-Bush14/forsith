pub trait Serializer {
    type Error;

    type Arg;
}

pub trait Serialize<T: ?Sized>: Serializer {
    fn serialize(value: &T, target: &mut Self::Arg) -> Result<(), Self::Error>;
}

pub trait SeqSerialize: Serializer {
    type Seq<'a>: SeqSerializer<Error = Self::Error>
    where
        Self: 'a;

    fn serialize_seq(len: Option<usize>, arg: &mut Self::Arg)
    -> Result<Self::Seq<'_>, Self::Error>;

    fn serialize_iter<'a, T>(
        iter: impl IntoIterator<Item = &'a T>,
        len: Option<usize>,
        arg: &mut Self::Arg,
    ) -> Result<(), Self::Error>
    where
        for<'s> <Self::Seq<'s> as SeqSerializer>::ItemSerializer: Serialize<T>,
        T: 'a + ?Sized,
    {
        let mut seq = Self::serialize_seq(len, arg)?;
        iter.into_iter()
            .try_for_each(|item| seq.serialize_item(item))?;
        seq.end()?;
        Ok(())
    }
}

pub trait SeqSerializer: Serializer {
    type ItemSerializer: Serializer<Error = Self::Error>;

    fn serialize_item<T: ?Sized>(
        &mut self,
        item: &T,
    ) -> Result<(), <Self::ItemSerializer as Serializer>::Error>
    where
        Self::ItemSerializer: Serialize<T>;

    fn end(self) -> Result<(), <Self::ItemSerializer as Serializer>::Error>;
}

pub trait MapSerialize: Serializer {
    type Map<'a>: MapSerializer<Error = Self::Error>
    where
        Self: 'a;

    fn serialize_map(len: Option<usize>, arg: &mut Self::Arg)
    -> Result<Self::Map<'_>, Self::Error>;

    fn serialize_iter_map<'a, K: 'a + ?Sized, V: 'a + ?Sized>(
        iter: impl IntoIterator<Item = (&'a K, &'a V)>,
        len: Option<usize>,
        arg: &'a mut Self::Arg,
    ) -> Result<(), Self::Error>
    where
        Self: 'a,
        Self::Map<'a>: MapSerializer<Error = Self::Error> + OwnedSerializer,
        <Self::Map<'a> as MapSerializer>::KeySerializer: Serialize<K, Error = Self::Error>,
        <Self::Map<'a> as MapSerializer>::ValueSerializer: Serialize<V, Error = Self::Error>,
    {
        let mut map = Self::serialize_map(len, arg)?;
        for (k, v) in iter {
            map.serialize_kv(k, v)?;
        }
        map.end()?;
        Ok(())
    }
}

pub trait MapSerializer: Serializer {
    type KeySerializer: Serializer<Error = Self::Error>;

    type ValueSerializer: Serializer<Error = Self::Error>;

    fn end(self) -> Result<(), Self::Error>;

    fn serialize_kv<K: ?Sized, V: ?Sized>(
        key: &K,
        value: &V,
        arg: &mut Self::Arg,
    ) -> Result<(), Self::Error>
    where
        Self::KeySerializer: Serialize<K, Error = Self::Error>,
        Self::ValueSerializer: Serialize<V, Error = Self::Error>;
}

impl<S, T> Serialize<[T]> for S
where
    S: SeqSerialize,
    for<'a> <<S as SeqSerialize>::Seq<'a> as SeqSerializer>::ItemSerializer: Serialize<T>,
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

pub trait OwnedSerializer: Serializer {
    fn target(&mut self) -> &mut Self::Arg;

    fn serialize<T: ?Sized>(&mut self, value: &T) -> Result<(), Self::Error>
    where
        Self: Serialize<T>,
    {
        <Self as Serialize<T>>::serialize(value, self.target())
    }

    fn serialize_seq(
        &mut self,
        len: Option<usize>,
    ) -> Result<<Self as SeqSerialize>::Seq<'_>, Self::Error>
    where
        Self: SeqSerialize,
    {
        <Self as SeqSerialize>::serialize_seq(len, self.target())
    }

    fn serialize_iter<'a, T>(
        &mut self,
        iter: impl IntoIterator<Item = &'a T>,
        len: Option<usize>,
    ) -> Result<(), Self::Error>
    where
        for<'s> <Self::Seq<'s> as SeqSerializer>::ItemSerializer: Serialize<T>,
        T: 'a + ?Sized,
        Self: SeqSerialize,
    {
        <Self as SeqSerialize>::serialize_iter(iter, len, self.target())
    }

    fn serialize_map(&mut self, len: Option<usize>) -> Result<Self::Map<'_>, Self::Error>
    where
        Self: MapSerialize,
    {
        <Self as MapSerialize>::serialize_map(len, self.target())
    }

    fn serialize_iter_map<'a, K: 'a + ?Sized, V: 'a + ?Sized>(
        &'a mut self,
        iter: impl IntoIterator<Item = (&'a K, &'a V)>,
        len: Option<usize>,
    ) -> Result<(), Self::Error>
    where
        Self: MapSerialize,
        Self::Map<'a>: MapSerializer<Error = Self::Error> + OwnedSerializer,
        <Self::Map<'a> as MapSerializer>::KeySerializer: Serialize<K, Error = Self::Error>,
        <Self::Map<'a> as MapSerializer>::ValueSerializer: Serialize<V, Error = Self::Error>,
    {
        <Self as MapSerialize>::serialize_iter_map(iter, len, self.target())
    }

    fn serialize_kv<K: ?Sized, V: ?Sized>(&mut self, key: &K, value: &V) -> Result<(), Self::Error>
    where
        Self: MapSerializer,
        Self::KeySerializer: Serialize<K, Error = Self::Error>,
        Self::ValueSerializer: Serialize<V, Error = Self::Error>,
    {
        <Self as MapSerializer>::serialize_kv(key, value, self.target())
    }
}
