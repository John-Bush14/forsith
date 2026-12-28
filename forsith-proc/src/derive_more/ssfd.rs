//! SSFD: Singular Struct-Field Derive
//! This module contains the helpers and implementations for derive macros operating on a single
//! field of a struct.

use forsith_base::{
    proc_macro::{
        Ident, TokenStream,
        items::{
            generating::impl_item,
            parsing::{DeriveInput, parse_derive_input},
            struct_definition::{StructDefinition, StructField, StructFields},
        },
    },
    quote,
};

pub fn choose_singular_struct_field<'a>(
    fields: &'a StructFields,
    attribute: &str,
) -> StructField<'a> {
    let mut attributed_fields = fields.iter().filter(|field| {
        field
            .attributes
            .iter()
            .any(|a| a.name.to_string() == attribute)
    });

    let field = attributed_fields.next().unwrap_or_else(|| {
        assert!(
            fields.len() == 1,
            "Only one field can be present in the struct if no field is marked with #[{attribute}]"
        );
        fields.get(0).unwrap()
    });

    assert!(
        attributed_fields.next().is_none(),
        "Only one field can be marked with #[{attribute}]"
    );

    field
}

pub fn singular_struct_field_derive(
    input: TokenStream,
    attribute: &str,
    derive: impl FnOnce(&StructDefinition, StructField) -> TokenStream,
) -> TokenStream {
    let DeriveInput::Struct(struct_def) = parse_derive_input(input) else {
        panic!("{attribute} can only be derived for structs");
    };

    let field = choose_singular_struct_field(&struct_def.fields, attribute);

    derive(&struct_def, field)
}

pub fn derive_deref(input: TokenStream) -> TokenStream {
    singular_struct_field_derive(input, "deref", |struct_def, deref_field| {
        impl_item(
            struct_def,
            Some(quote!(std::ops::Deref)),
            quote!(
                type Target = (@ deref_field.ty);

                fn deref(&self) -> &Self::Target {
                    &self.(@ deref_field.name)
                }
            ),
        )
    })
}

pub fn derive_deref_mut(input: TokenStream) -> TokenStream {
    singular_struct_field_derive(input, "deref_mut", |struct_def, deref_field| {
        impl_item(
            struct_def,
            Some(quote!(std::ops::DerefMut)),
            quote!(
                fn deref_mut(&mut self) -> &mut Self::Target {
                    &mut self.(@ deref_field.name)
                }
            ),
        )
    })
}

pub fn derive_index(input: TokenStream) -> TokenStream {
    singular_struct_field_derive(input, "index", |struct_def, index_field| {
        impl_item(
            struct_def,
            Some(quote!(std::ops::Index<usize>)),
            quote!(
                type Output = <(@ index_field.ty) as std::ops::Index<usize>>::Output;

                fn index(&self, index: usize) -> &Self::Output {
                    &self.(@ index_field.name)[index]
                }
            ),
        )
    })
}

pub fn derive_index_mut(input: TokenStream) -> TokenStream {
    singular_struct_field_derive(input, "index_mut", |struct_def, index_field| {
        impl_item(
            struct_def,
            Some(quote!(std::ops::IndexMut<usize>)),
            quote!(
                fn index_mut(&mut self, index: usize) -> &mut Self::Output {
                    &mut self.(@ index_field.name)[index]
                }
            ),
        )
    })
}

macro_rules! operators {
    (UNARY {$($traitu:ident ($fnu:ident)),+}, BINARY {$($traitb:ident ($fnb:ident)),+}) => {
        $(
            pub fn $fnu(input: TokenStream) -> TokenStream {
                derive_unary_op(input, stringify!($fnu), Ident::new(stringify!($traitu)))
            }
        )+

        $(
            pub fn $fnb(input: TokenStream) -> TokenStream {
                derive_binary_op(input, stringify!($fnb), Ident::new(stringify!($traitb)))
            }
        )+
    };
}

operators! {
    UNARY {
        Not (not),
        Neg (neg)
    },
    BINARY {
        Add (add),
        Sub (sub),
        Mul (mul),
        Div (div),
        Rem (rem),
        BitAnd (bitand),
        BitOr (bitor),
        BitXor (bitxor)
    }
}

fn derive_unary_op(input: TokenStream, method: &str, r#trait: Ident) -> TokenStream {
    let attribute = method;
    let method = Ident::new(method);

    singular_struct_field_derive(input, attribute, move |struct_def, field| {
        impl_item(
            struct_def,
            Some(quote!(std::ops::(@ r#trait))),
            quote!(
                type Output = Self;

                #[allow(clippy::needless_update)]
                fn (@ &method)(self) -> Self::Output {
                    Self {
                        (@ &field.name): self.(@ field.name).(@ method)(),
                        ..self
                    }
                }
            ),
        )
    })
}

fn derive_binary_op(input: TokenStream, method: &str, op_trait: Ident) -> TokenStream {
    let attribute = method;
    let method = Ident::new(method);

    singular_struct_field_derive(input, attribute, move |struct_def, field| {
        impl_item(
            struct_def,
            Some(quote!(std::ops::(@ op_trait))),
            quote!(
                type Output = Self;

                #[allow(clippy::needless_update)]
                fn (@ &method)(self, rhs: Self) -> Self::Output {
                    Self {
                        (@ &field.name): self.(@ &field.name).(@ method)(rhs.(@ field.name)),
                        ..self
                    }
                }
            ),
        )
    })
}
