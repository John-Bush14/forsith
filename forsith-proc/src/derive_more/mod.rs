use forsith_base::{
    casing::{Casing, change_casing},
    proc_macro::{
        Ident, TokenStream,
        items::{
            ItemDefinition,
            enum_definition::{EnumDefinition, EnumVariantFields},
            generating::impl_item,
            parsing::{DeriveInput, parse_derive_input},
        },
    },
    quote,
};

mod convert;
pub use convert::*;

mod ssfd;
pub use ssfd::*;

mod fmt;
pub use fmt::*;

pub fn derive_variant_try_unwrap(input: TokenStream) -> TokenStream {
    let DeriveInput::Enum(enum_def) = parse_derive_input(input) else {
        panic!("VariantTryUnwrap can only be derived for enums");
    };

    let try_unwrap_functions = enum_def.variants.iter().map(|variant| {
        let func_name = Ident::new(&format!("try_unwrap_{}", change_casing(&variant.ident.to_string(), Casing::Snake)));

        let ty = match &variant.fields {
            EnumVariantFields::Tuple(fields) if fields.len() == 1 => fields[0].ty.clone(),
            EnumVariantFields::Tuple(fields) => quote!(((@ fields.iter().map(|field| &field.ty).fold(TokenStream::new(), |tt, ty| quote!((@ tt)(@ ty), ))))),
            EnumVariantFields::Unit => quote!(()),
            EnumVariantFields::Struct(_) => panic!("VariantTryUnwrap can only be derived for tuple variants"),
        };

        let usage_pattern = match &variant.fields {
            EnumVariantFields::Tuple(fields) if fields.len() == 1 => quote!(_0),
            EnumVariantFields::Tuple(_) => variant.unpack_pattern(),
            EnumVariantFields::Unit => quote!(()),
            EnumVariantFields::Struct(_) => unreachable!(),
        };

        quote!(
            #[doc = concat!("Tries to unwrap the enum if it is the variant `", stringify!(( @ &variant.ident )), "`.")]
            #[inline]
            pub fn (@ func_name)(self) -> core::result::Result<(@ &ty), Self> {
                match self {
                    Self::(@ &variant.ident)(@ variant.unpack_pattern()) => Ok((@ usage_pattern)),
                    _ => Err(self),
                }
            }
        )
    }).collect();

    impl_item(&enum_def, None, try_unwrap_functions)
}

pub fn derive_variant_unwrap(input: TokenStream) -> TokenStream {
    let DeriveInput::Enum(enum_def) = parse_derive_input(input) else {
        panic!("VariantUnwrap can only be derived for enums");
    };

    let unwrap_functions = enum_def.variants.iter().map(|variant| {
        let func_name = Ident::new(&format!("unwrap_{}", change_casing(&variant.ident.to_string(), Casing::Snake)));

        quote!(
            #[doc = concat!("Unwraps the enum if it is the variant `", stringify!(( @ &variant.ident )), "`.")]
            #[inline]
            pub fn (@ func_name)(self) -> (@ &variant.fields.get_unnamed(0).unwrap().ty) {
                match self {
                    Self::(@ &variant.ident)(value) => value,
                    _ => panic!(concat!("Expected variant `", stringify!(( @ &variant.ident )), "`")),
                }
            }
        )
    }).collect();

    impl_item(&enum_def, None, unwrap_functions)
}

pub fn derive_is_variant(input: TokenStream) -> TokenStream {
    let DeriveInput::Enum(enum_def) = parse_derive_input(input) else {
        panic!("IsVariant can only be derived for enums");
    };

    let is_variant_functions = enum_def.variants.iter().map(|variant| {
        let func_name = Ident::new(&format!("is_{}", change_casing(&variant.ident.to_string(), Casing::Snake)));

        quote!(
            #[doc = concat!("Returns `true` if the enum is the variant `", stringify!(#variant_ident), "`.")]
            #[inline]
            pub const fn (@ func_name)(&self) -> bool {
                matches!(self, Self::(@ &variant.ident){..})
            }
        )
    }).collect();

    impl_item(&enum_def, None, is_variant_functions)
}

#[allow(unreachable_patterns)]
pub fn derive_error(input: TokenStream) -> TokenStream {
    match parse_derive_input(input) {
        DeriveInput::Enum(enum_def) => {
            quote! {
                (@ impl_error(&enum_def))
                (@ handle_from_attributes_enum(&enum_def))
            }
        }
        DeriveInput::Struct(struct_def) => impl_error(&struct_def),
        _ => unimplemented!("Error can only be derived for enums and structs"),
    }
}

fn handle_from_attributes_enum(enum_def: &EnumDefinition) -> TokenStream {
    enum_def
        .variants
        .iter()
        .filter_map(|variant| {
            let _attr = variant.fields.get_unnamed(0).and_then(|field| {
                field
                    .attributes
                    .iter()
                    .find(|attr| attr.name == Ident::new("from"))
            })?;

            assert!(
                variant.fields.len() == 1,
                "Only single-field variants can be marked with #[from]"
            );
            let field = &variant.fields.get_unnamed(0).unwrap();
            let ty = &field.ty;

            Some(quote! {
                (@ impl_item(enum_def, Some(quote!(core::convert::From<(@ ty)>)), quote!(
                    fn from(value: (@ ty)) -> Self {
                        Self::(@ &variant.ident)(value)
                    }
                )))
            })
        })
        .collect()
}

fn impl_error(def: &impl ItemDefinition) -> TokenStream {
    impl_item(def, Some(quote!(core::error::Error)), TokenStream::new())
}
