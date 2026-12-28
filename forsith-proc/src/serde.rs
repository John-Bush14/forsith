use std::iter::once;

use forsith_base::{
    proc_macro::{
        Delimiter, Group, Ident, Literal, TokenStream, TokenTree,
        items::{
            Attribute, FunctionDefinition, FunctionParam, ItemDefinition, Visibility,
            enum_definition::{EnumDefinition, EnumVariantFields},
            generics_definition::{GenericParam, WhereClause},
            parsing::{DeriveInput, parse_derive_input},
            struct_definition::{
                NamedStructField, StructDefinition, StructFields, UnnamedStructField,
            },
        },
        quote::ToTokens,
    },
    quote,
};

const ITEM: fn() -> Ident = || Ident::new("item");
const ARG: fn() -> Ident = || Ident::new("arg");

pub fn derive_serialize(input: TokenStream) -> TokenStream {
    let input = parse_derive_input(input);

    #[allow(unreachable_patterns)]
    match input {
        DeriveInput::Struct(struct_def) => derive_serialize_struct(&struct_def),
        DeriveInput::Enum(enum_def) => derive_serialize_enum(&enum_def),
        _ => unimplemented!("Serialize can only be derived for structs and enums"),
    }
}

pub struct ValueType {
    pub ty: TokenStream,
    pub value: TokenStream,
}

// first one always type
enum Serializes {
    Single(ValueType),
    Seq(Vec<ValueType>),
    Map(Vec<(ValueType, ValueType)>),
}

impl Serializes {
    fn where_clauses(&self) -> Vec<WhereClause> {
        match self {
            Self::Single(vt) => vec![WhereClause(
                quote!(__S),
                quote!(serde::Serialize<(@ &vt.ty)>),
            )],
            Self::Seq(vts) => vec![
                WhereClause(quote!(__S), quote!(serde::SeqSerialize + serde::Serializer)),
                WhereClause(
                    quote!(for<'__s> <__S::Seq<'__s> as serde::SeqSerializer>::ItemSerializer),
                    vts.iter()
                        .map(|vt| quote!(serde::Serialize<(@ &vt.ty)>))
                        .fold(
                            quote!(serde::Serializer),
                            |acc, clause| quote!((@ acc) + (@ clause)),
                        ),
                ),
            ],
            Self::Map(kvs) => vec![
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
                    kvs.iter()
                        .map(|(k, v)| {
                            quote!(
                                serde::Serialize<(@ &k.ty)>
                                + serde::Serialize<(@ &v.ty)>
                            )
                        })
                        .fold(
                            quote!(serde::Serializer),
                            |acc, clause| quote!((@ acc) + (@ clause)),
                        ),
                ),
            ],
        }
    }

    fn serialize_body(&self, arg: &Ident) -> TokenStream {
        match self {
            Self::Single(vt) => quote! {
                <__S as serde::Serialize<(@ &vt.ty)>>::serialize(
                    (@ &vt.value),
                    (@ arg),
                )
            },
            Self::Seq(vts) => {
                let mut body = quote! {
                    let mut seq = <__S as serde::SeqSerialize>::serialize_seq(Some((@ Literal::Integer(vts.len(), None))), (@ arg))?;
                };

                for vt in vts {
                    body.extend(quote! {
                        <__S::Seq<'_> as serde::SeqSerializer>::serialize_item(
                            &mut seq,
                            (@ &vt.value),
                        )?;
                    });
                }

                body.extend(quote! {
                    <__S::Seq<'_> as serde::SeqSerializer>::end(seq)
                });

                body
            }
            Self::Map(kvs) => {
                let mut body = quote! {
                    let mut map = <__S as serde::MapSerialize>::serialize_map(Some((@ Literal::Integer(kvs.len(), None))), (@ arg))?;
                };

                for (k, v) in kvs {
                    body.extend(quote! {
                        <__S::Map<'_> as serde::OwnedSerializer>::serialize_kv(
                            &mut map,
                            (@ &k.value),
                            (@ &v.value),
                        )?;
                    });
                }

                body.extend(quote! {
                    <__S::Map<'_> as serde::MapSerializer>::end(map)
                });

                body
            }
        }
    }

    fn push_map_or_seq(&mut self, key: ValueType, value: ValueType) {
        match self {
            Self::Single(_) => {
                panic!("Cannot push to a single value type");
            }
            Self::Seq(vts) => {
                vts.push(value);
            }
            Self::Map(kvs) => {
                kvs.push((key, value));
            }
        }
    }

    fn full_derive(&self, item: &impl ItemDefinition) -> TokenStream {
        let mut impl_generics = item.generics().clone();
        impl_generics
            .params
            .push(GenericParam::Type(Ident::new("__S"), TokenStream::new()));
        impl_generics.where_clauses.extend(self.where_clauses());

        quote! {
            impl (@ impl_generics.param_definition())  serde::Serialize<(@ item.name()) (@ item.generics().param_usage(None))> for __S (@ impl_generics.where_clause_definition()) {
                fn serialize((@ ITEM()): &(@ item.name()) (@ item.generics().param_usage(None)), arg: &mut __S::Arg) -> Result<(), __S::Error> {
                    (@ self.serialize_body(&ARG()) )
                }
            }
        }
    }
}

fn derive_serialize_struct(def: &StructDefinition) -> TokenStream {
    if matches!(def.fields, StructFields::Unit) {
        return Serializes::Single(ValueType {
            ty: quote!(()),
            value: quote!(&()),
        })
        .full_derive(def);
    }

    let item = ITEM();
    let arg = ARG();

    let mut serializes = match def.fields {
        StructFields::Named(_) => Serializes::Map(vec![]),
        StructFields::Tuple(_) => Serializes::Seq(vec![]),
        StructFields::Unit => unreachable!(),
    };

    for field in def.fields.iter() {
        if field.attributes.iter().any(|attr| {
            attr.name.to_string() == "serde"
                && attr.args.as_ref().is_some_and(|args| {
                    args.stream().first().is_some_and(
                        |tt| matches!(tt, TokenTree::Literal(Literal::Str(s)) if s == "skip"),
                    )
                })
        }) {
            continue;
        }

        serializes.push_map_or_seq(
            ValueType {
                ty: quote!(str),
                value: quote!((@ Literal::Str(field.name.to_string()))),
            },
            ValueType {
                ty: quote!((@ field.ty)),
                value: quote!(&(@ &item).(@ &field.name)),
            },
        );
    }

    let mut impl_generics = def.generics.clone();
    impl_generics
        .params
        .push(GenericParam::Type(Ident::new("__S"), TokenStream::new()));

    impl_generics
        .where_clauses
        .extend(serializes.where_clauses());

    let body = serializes.serialize_body(&arg);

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

fn derive_serialize_enum(def: &EnumDefinition) -> TokenStream {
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

    for variant in &def.variants {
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

        let variant_ty = if matches!(variant.fields, EnumVariantFields::Unit) {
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
                EnumVariantFields::Unit => unreachable!(),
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

            let group = use_pattern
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
