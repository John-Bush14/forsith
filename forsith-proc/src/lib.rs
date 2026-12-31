#![warn(clippy::all, clippy::pedantic, clippy::nursery)]

extern crate proc_macro;
use proc_macro::TokenStream;

mod derive_more;

mod paste;

mod serde;

macro_rules! derive_macros {
    ($($name:ident $(#[$($att:ident),+ $(,)?])? => $func:path ),* $(,)?) => {
        $(
            #[allow(non_snake_case)]
            #[proc_macro_derive($name $(, attributes($($att),+))? )]
            pub fn $name(input: TokenStream) -> TokenStream {
                $func(input.into()).into()
            }
        )*
    };
}

#[allow(clippy::wildcard_imports)]
use derive_more::*;
derive_macros! {
    IsVariant => derive_is_variant,
    UnwrapVariant => derive_variant_unwrap,
    TryUnwrapVariant => derive_variant_try_unwrap,
    Deref #[deref] => derive_deref,
    DerefMut #[deref_mut] => derive_deref_mut,
    Index #[index] => derive_index,
    IndexMut #[index_mut] => derive_index_mut,
    FromNum #[default] => derive_from_num,
    TryFromNum => derive_try_from_num,
    IntoNum => derive_into_num,
    TryIntoNum => derive_try_into_num,
    Not #[not] => not,
    Add #[add] => add,
    Sub #[sub] => sub,
    Mul #[mul] => mul,
    Div #[div] => div,
    Rem #[rem] => rem,
    Neg #[neg] => neg,
    BitAnd #[bitand] => bitand,
    BitOr #[bitor] => bitor,
    BitXor #[bitxor] => bitxor,
    Display #[display] => display,
    Octal #[octal] => octal,
    LowerHex #[lower_hex] => lower_hex,
    UpperHex #[upper_hex] => upper_hex,
    Binary #[binary] => binary,
    Pointer #[pointer] => pointer,
    LowerExp #[lower_exp] => lower_exp,
    UpperExp #[upper_exp] => upper_exp,
    Error #[from] => derive_error,
    Serialize #[serde] => serde::derive_serialize,
}

#[proc_macro]
pub fn paste(input: TokenStream) -> TokenStream {
    paste::paste(input.into()).into()
}
