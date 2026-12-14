pub trait Deserializer {
    type Error;

    type Arg;
}

pub trait Deserialize<T>: Deserializer {
    fn deserialize(arg: &mut Self::Arg) -> Result<T, Self::Error>;
}

pub trait DeserializeOptional<T>: Deserializer {
    fn deserialize_opt(arg: &mut Self::Arg) -> Result<Option<T>, Self::Error>;
}

pub trait SeqDeserialize: Deserializer {
    type Seq<'a>: Deserializer<Error = Self::Error>
    where
        Self: 'a;

    fn deserialize_seq(arg: &mut Self::Arg) -> Result<(Self::Seq<'_>, Option<usize>), Self::Error>;

    fn deserialize_iter<'a, T>(
        arg: &'a mut Self::Arg,
    ) -> Result<impl Iterator<Item = Result<T, Self::Error>> + 'a, Self::Error>
    where
        for<'s> Self::Seq<'s>: DeserializeOptional<T> + OwnedDeserializer,
        Self: 'a,
    {
        let (mut seq, len) = Self::deserialize_seq(arg)?;
        Ok((0..len.unwrap_or(usize::MAX)).map_while(move |_| seq.deserialize_opt().transpose()))
    }
}

pub trait MapDeserialize: Deserializer {
    type Map<'a>: Deserializer<Error = Self::Error> + MapDeserializer
    where
        Self: 'a;

    fn deserialize_map(arg: &mut Self::Arg) -> Result<(Self::Map<'_>, Option<usize>), Self::Error>;

    #[allow(clippy::type_complexity)]
    fn deserialize_iter_map<'a, K: 'a, V: 'a>(
        arg: &'a mut Self::Arg,
    ) -> Result<impl Iterator<Item = Result<(K, V), Self::Error>> + 'a, Self::Error>
    where
        Self::Map<'a>: MapDeserializer + OwnedDeserializer,
        <Self::Map<'a> as MapDeserializer>::KeyDeserializer: Deserialize<K>,
        <Self::Map<'a> as MapDeserializer>::ValueDeserializer: Deserialize<V>,
        Self: 'a,
    {
        let (mut map, len) = Self::deserialize_map(arg)?;
        Ok((0..len.unwrap_or(usize::MAX)).map_while(move |_| map.deserialize_kv().transpose()))
    }
}

pub trait MapDeserializer: Deserializer {
    type KeyDeserializer: Deserializer<Error = Self::Error>;

    type ValueDeserializer: Deserializer<Error = Self::Error>;

    fn deserialize_kv<K, V>(arg: &mut Self::Arg) -> Result<Option<(K, V)>, Self::Error>
    where
        Self::KeyDeserializer: Deserialize<K>,
        Self::ValueDeserializer: Deserialize<V>;
}

impl<K, V, D> DeserializeOptional<(K, V)> for D
where
    D: MapDeserializer,
    D::KeyDeserializer: Deserialize<K>,
    D::ValueDeserializer: Deserialize<V>,
{
    fn deserialize_opt(arg: &mut Self::Arg) -> Result<Option<(K, V)>, Self::Error> {
        Self::deserialize_kv(arg)
    }
}

impl<'a, S> Deserialize<String> for S
where
    S: Deserializer + Deserialize<&'a str>,
{
    fn deserialize(arg: &mut Self::Arg) -> Result<String, Self::Error> {
        Self::deserialize(arg).map(std::string::ToString::to_string)
    }
}

pub trait OwnedDeserializer: Deserializer {
    fn arg(&mut self) -> &mut Self::Arg;

    fn deserialize<T>(&mut self) -> Result<T, Self::Error>
    where
        Self: Deserialize<T>,
    {
        <Self as Deserialize<T>>::deserialize(self.arg())
    }

    fn deserialize_opt<T>(&mut self) -> Result<Option<T>, Self::Error>
    where
        Self: DeserializeOptional<T>,
    {
        <Self as DeserializeOptional<T>>::deserialize_opt(self.arg())
    }

    fn deserialize_seq(&mut self) -> Result<(Self::Seq<'_>, Option<usize>), Self::Error>
    where
        Self: SeqDeserialize,
    {
        <Self as SeqDeserialize>::deserialize_seq(self.arg())
    }

    fn deserialize_map(&mut self) -> Result<(Self::Map<'_>, Option<usize>), Self::Error>
    where
        Self: MapDeserialize,
    {
        <Self as MapDeserialize>::deserialize_map(self.arg())
    }

    fn deserialize_kv<K, V>(&mut self) -> Result<Option<(K, V)>, Self::Error>
    where
        Self: MapDeserializer,
        Self::KeyDeserializer: Deserialize<K>,
        Self::ValueDeserializer: Deserialize<V>,
    {
        <Self as MapDeserializer>::deserialize_kv(self.arg())
    }
}
