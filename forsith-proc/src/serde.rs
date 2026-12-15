use std::iter::once;

use forsith_base::{
    proc_macro::{
        Delimiter, Group, Ident, Literal, Punct, TokenStream, TokenTree,
        items::{
            Attribute, FunctionDefinition, FunctionParam, Visibility,
            enum_definition::{EnumDefinition, EnumVariantFields},
            generics_definition::{GenericParam, WhereClause},
            parsing::{DeriveInput, parse_derive_input},
            struct_definition::{
                NamedStructField, StructDefinition, StructFields, UnnamedStructField,
            },
        },
        quote::ToTokens,
        token_stream::literal,
    },
    quote,
};

pub fn derive_serialize(input: TokenStream) -> TokenStream {
    let input = parse_derive_input(input);

    match input {
        DeriveInput::Struct(struct_def) => derive_serialize_struct(&struct_def),
        DeriveInput::Enum(enum_def) => derive_serialize_enum(enum_def),
        _ => unimplemented!("Serialize can only be derived for structs and enums"),
    }
}

fn derive_serialize_struct(def: &StructDefinition) -> TokenStream {
    if matches!(def.fields, StructFields::Unit) {
        return quote! {
            impl<__S, (@ def.generics.inner_param_definitions())> serde::Serialize<(@ &def.name) (@ def.generics.param_usage(None))> for __S
            where
                __S: serde::Serializer + serde::Serialize<()>,
                (@ def.generics.inner_where_clause_definition())
            {
                fn serialize(&_: &(@ &def.name) (@ def.generics.param_usage(None)), arg: &mut __S::Arg) -> Result<(), __S::Error> {
                    <__S as serde::Serialize<()>>::serialize(&(), arg)
                }
            }
        };
    }

    let tuple = matches!(def.fields, StructFields::Tuple(_));

    let mut serialize_clauses = quote!(serde::Serializer);
    let item = Ident::new("item");
    let arg = Ident::new("arg");
    let mut body = if tuple {
        quote! {
            let mut seq = <__S as serde::SeqSerialize>::serialize_seq(Some((@ Literal::Integer(def.fields.len(), None))), (@ &arg))?;
        }
    } else {
        quote! {
            let mut map = <__S as serde::MapSerialize>::serialize_map(Some((@ Literal::Integer(def.fields.len(), None))), (@ &arg))?;
        }
    };

    for field in def.fields.iter() {
        if field.attributes.iter().any(|attr| {
            attr.name.to_string() == "serde"
                && attr.args.as_ref().is_some_and(|args| {
                    args.stream().get(0).is_some_and(
                        |tt| matches!(tt, TokenTree::Literal(Literal::Str(s)) if s == "skip"),
                    )
                })
        }) {
            continue;
        }

        serialize_clauses.extend(quote!(+ serde::Serialize<(@ field.ty)>));

        if tuple {
            body.extend(quote! {
                <__S::Seq<'_> as serde::SeqSerializer>::serialize_item(
                    &mut seq,
                    &(@ &item).(@ &field.name),
                )?;
            });
        } else {
            body.extend(quote! {
                <__S::Map<'_> as serde::OwnedSerializer>::serialize_kv(
                    &mut map,
                    (@ Literal::Str(field.name.to_string())),
                    &(@ &item).(@ &field.name),
                )?;
            });
        }
    }

    let mut impl_generics = def.generics.clone();
    impl_generics
        .params
        .push(GenericParam::Type(Ident::new("__S"), TokenStream::new()));
    if tuple {
        body.extend(quote! {
            <__S::Seq<'_> as serde::SeqSerializer>::end(seq)
        });

        impl_generics.where_clauses.extend([
            WhereClause(quote!(__S), quote!(serde::SeqSerialize + serde::Serializer)),
            WhereClause(
                quote!(for<'__s> <__S::Seq<'__s> as serde::SeqSerializer>::ItemSerializer),
                serialize_clauses,
            ),
        ]);
    } else {
        body.extend(quote! {
            <__S::Map<'_> as serde::MapSerializer>::end(map)
        });

        impl_generics.where_clauses.extend([
            WhereClause(quote!(__S), quote!(serde::MapSerialize + serde::Serializer)),
            WhereClause(
                quote!(for<'__s> __S::Map<'__s>),
                quote!(serde::OwnedSerializer),
            ),
            WhereClause(
                quote!(for<'__s> <__S::Map<'__s> as serde::MapSerializer>::KeySerializer),
                quote!(serde::Serialize<str>),
            ),
            WhereClause(
                quote!(for<'__s> <__S::Map<'__s> as serde::MapSerializer>::ValueSerializer),
                serialize_clauses,
            ),
        ]);
    }

    let func = FunctionDefinition {
        params: vec![
            FunctionParam {
                pattern: quote!((@ item)),
                ty: quote!(&(@ &def.name) (@ def.generics.param_usage(None))),
            },
            FunctionParam {
                pattern: quote!((@ arg)),
                ty: quote!(&mut __S::Arg),
            },
        ],
        ret_ty: Some(quote!(Result<(), __S::Error>)),
        body: Some(body),
        ..FunctionDefinition::unit_func(Ident::new("serialize"))
    };

    quote! {
        impl (@ impl_generics.param_definition())  serde::Serialize<(@ &def.name) (@ def.generics.param_usage(None))> for __S (@ impl_generics.where_clause_definition()) {
            (@ &func)
        }
    }
}

fn derive_serialize_enum(def: EnumDefinition) -> TokenStream {
    let mut impl_generics = def.generics.clone();

    let item = Ident::new("item");
    let arg = Ident::new("arg");

    let all_unit = def
        .variants
        .iter()
        .all(|v| matches!(v.fields, EnumVariantFields::Unit));

    let mut serialize_clauses = quote!(serde::Serialize<str>);
    let mut cases = TokenStream::new();
    let mut outer_body = TokenStream::new();

    for variant in def.variants.iter() {
        cases.extend(quote! {(@ &def.name) (@ def.generics.param_usage(None))::(@ &variant.ident) (@ variant.unpack_pattern()) => });

        if all_unit {
            cases.extend(quote! {
                <__S as serde::Serialize<str>>::serialize(
                    (@ Literal::Str(variant.ident.to_string())),
                    (@ &arg),
                ),
            });

            continue;
        }

        let variant_ty = if let EnumVariantFields::Unit = variant.fields {
            quote!(())
        } else {
            let phantom = UnnamedStructField {
                ty: quote! {core::marker::PhantomData<((@ def.generics.inner_param_usage(None)))>},
                visibility: Visibility::Private,
                attributes: vec![Attribute {
                    name: Ident::new("serde"),
                    args: Some(Group::new(
                        Delimiter::Parenthesis,
                        quote!((@ Literal::Str("skip".to_string()))),
                    )),
                }],
            };

            let fields = match variant.fields {
                EnumVariantFields::Struct(ref fields) => StructFields::Named(
                    fields
                        .iter()
                        .map(|f| NamedStructField {
                            name: f.name.clone(),
                            field: UnnamedStructField {
                                visibility: Visibility::Private,
                                ty: quote!(&'__a (@ &f.field.ty)),
                                attributes: vec![],
                            },
                        })
                        .chain(once(NamedStructField {
                            name: Ident::new("__phantom"),
                            field: phantom,
                        }))
                        .collect(),
                ),
                EnumVariantFields::Tuple(ref fields) => StructFields::Tuple(
                    fields
                        .iter()
                        .map(|f| UnnamedStructField {
                            visibility: Visibility::Private,
                            ty: quote!(&'__a (@ &f.ty)),
                            attributes: vec![],
                        })
                        .chain(once(phantom))
                        .collect(),
                ),
                _ => unreachable!(),
            };

            let mut struct_def = StructDefinition {
                name: Ident::new(&format!("__{}", variant.ident)),
                fields,
                generics: def.generics.clone(),
                visibility: Visibility::Private,
                attributes: vec![],
            };

            struct_def
                .generics
                .params
                .push(GenericParam::Lifetime(Ident::new("__a")));

            outer_body.extend(derive_serialize_struct(&struct_def));

            match struct_def.fields {
                StructFields::Unit => unreachable!(),
                StructFields::Tuple(ref mut fields) => {
                    fields.last_mut().unwrap().attributes = vec![];
                }
                StructFields::Named(ref mut fields) => {
                    fields.last_mut().unwrap().field.attributes = vec![];
                }
            }

            struct_def.to_tokens(&mut outer_body);

            *struct_def.generics.params.last_mut().unwrap() =
                GenericParam::Lifetime(Ident::new("__s"));
            serialize_clauses.extend(quote!(+ serde::Serialize<(@ &struct_def.name) (@ struct_def.generics.param_usage(None))>));

            match struct_def.fields {
                StructFields::Unit => unreachable!(),
                StructFields::Tuple(ref mut fields) => {
                    fields.pop().unwrap();
                }
                StructFields::Named(ref mut fields) => {
                    fields.pop().unwrap();
                }
            }
            *struct_def.generics.params.last_mut().unwrap() =
                GenericParam::Lifetime(Ident::new("_"));

            let mut use_pattern = struct_def.fields.use_pattern();

            let mut group = use_pattern
                .iter_mut()
                .find_map(|tt| match tt {
                    TokenTree::Group(group) => Some(group),
                    _ => None,
                })
                .unwrap();

            if matches!(struct_def.fields, StructFields::Named(_)) {
                group.stream.extend(quote!(__phantom: ));
            }

            group.stream.extend(quote!(core::marker::PhantomData));

            quote!((@ &struct_def.name)::(@ struct_def.generics.param_usage(None)) (@ use_pattern))
        };

        cases.extend(quote! {{
            let mut seq = <__S as serde::SeqSerialize>::serialize_seq(Some((@ Literal::Integer(2, None))), (@ &arg))?;
            <__S::Seq<'_> as serde::SeqSerializer>::serialize_item(&mut seq, (@ Literal::Str(variant.ident.to_string())))?;
            <__S::Seq<'_> as serde::SeqSerializer>::serialize_item(&mut seq, &(@ variant_ty))?;
            <__S::Seq<'_> as serde::SeqSerializer>::end(seq)
        },});
    }

    impl_generics
        .params
        .push(GenericParam::Type(Ident::new("__S"), TokenStream::new()));

    if def
        .variants
        .iter()
        .any(|v| !matches!(v.fields, EnumVariantFields::Unit))
    {
        serialize_clauses.extend(quote!(+ serde::Serialize<()>));
    }

    if all_unit {
        impl_generics
            .where_clauses
            .extend([WhereClause(quote!(__S), serialize_clauses)]);
    } else {
        impl_generics
            .params
            .push(GenericParam::Lifetime(Ident::new("__a")));

        impl_generics.where_clauses.extend([
            WhereClause(quote!(__S), quote!(serde::SeqSerialize)),
            WhereClause(
                quote!(for<'__s> <__S::Seq<'__s> as serde::SeqSerializer>::ItemSerializer),
                serialize_clauses,
            ),
        ]);
    }

    let func = FunctionDefinition {
        params: vec![
            FunctionParam {
                pattern: quote!((@ &item)),
                ty: quote!(&(@ &def.name) (@ def.generics.param_usage(None))),
            },
            FunctionParam {
                pattern: quote!((@ arg)),
                ty: quote!(&mut __S::Arg),
            },
        ],
        ret_ty: Some(quote!(Result<(), __S::Error>)),
        body: Some(quote! {
            match (@ &item) {
                (@ cases)
            }
        }),
        ..FunctionDefinition::unit_func(Ident::new("serialize"))
    };

    quote! {
        (@ outer_body)

        impl (@ impl_generics.param_definition())  serde::Serialize<(@ &def.name) (@ def.generics.param_usage(None))> for __S (@ impl_generics.where_clause_definition()) {
            (@ &func)
        }
    }
}
