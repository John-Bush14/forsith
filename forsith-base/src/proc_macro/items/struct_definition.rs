use core::iter::Peekable;

use crate::{
    proc_macro::{
        Delimiter, Group, Ident, Literal, Punct, PunctChar, TokenStream, TokenTree,
        items::{
            Attribute, GenericsDefinition, ItemDefinition, ItemPrefix, ItemType, Visibility,
            generics_definition::WhereClause,
            parsing::{parse_attributed_fields_generic, parse_type_until},
        },
        quote::ToTokens,
    },
    quote,
};

#[derive(Debug, Clone)]
pub struct NamedStructField {
    pub name: Ident,
    pub field: UnnamedStructField,
}

#[derive(Debug, Clone)]
pub struct UnnamedStructField {
    pub ty: TokenStream,
    pub visibility: Visibility,
    pub attributes: Vec<Attribute>,
}

#[derive(Debug, Clone)]
pub struct StructField<'a> {
    pub name: TokenTree,
    pub ty: &'a TokenStream,
    pub visibility: &'a Visibility,
    pub attributes: &'a Vec<Attribute>,
}

#[derive(Debug)]
pub struct StructFieldMut<'a> {
    pub name: TokenTree,
    pub ty: &'a mut TokenStream,
    pub visibility: &'a mut Visibility,
    pub attributes: &'a mut Vec<Attribute>,
}

#[derive(Debug, Clone)]
pub enum StructFields {
    Named(Vec<NamedStructField>),
    Tuple(Vec<UnnamedStructField>),
    Unit,
}

impl UnnamedStructField {
    pub fn parse(
        stream: &mut Peekable<impl Iterator<Item = TokenTree>>,
        attributes: Vec<Attribute>,
    ) -> Self {
        Self {
            visibility: Visibility::parse_or_default(stream),
            ty: parse_type_until(stream, |tt| tt.is_punct(PunctChar::Comma), true),
            attributes,
        }
    }

    #[must_use]
    pub const fn named(self, name: Ident) -> NamedStructField {
        NamedStructField { name, field: self }
    }

    #[must_use]
    pub const fn new_private(ty: TokenStream) -> Self {
        Self {
            ty,
            visibility: Visibility::Private,
            attributes: Vec::new(),
        }
    }
}

impl NamedStructField {
    pub fn parse(
        stream: &mut Peekable<impl Iterator<Item = TokenTree>>,
        attributes: Vec<Attribute>,
    ) -> Self {
        let visibility = Visibility::parse_or_default(stream);

        let name = stream
            .next()
            .expect("Expected field name, found None")
            .ident()
            .expect("Expected field name to be an ident");

        assert!(
            stream
                .next()
                .is_some_and(|tt| tt.is_punct(PunctChar::Colon)),
            "Expected colon after field name`"
        );

        Self {
            name,
            field: UnnamedStructField {
                ty: parse_type_until(stream, |tt| tt.is_punct(PunctChar::Comma), true),
                visibility,
                attributes,
            },
        }
    }
}

impl StructFields {
    #[must_use]
    pub const fn len(&self) -> usize {
        match self {
            Self::Named(fields) => fields.len(),
            Self::Tuple(fields) => fields.len(),
            Self::Unit => 0,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = StructField<'_>> {
        (0..self.len()).map(move |i| self.get(i).expect("Should not happen"))
    }

    #[must_use]
    pub fn get(&self, index: usize) -> Option<StructField<'_>> {
        match self {
            Self::Named(fields) => fields.get(index).map(|f| StructField {
                name: TokenTree::Ident(f.name.clone()),
                ty: &f.field.ty,
                visibility: &f.field.visibility,
                attributes: &f.field.attributes,
            }),
            Self::Tuple(fields) => fields.get(index).map(|f| StructField {
                name: TokenTree::Literal(Literal::Integer(index.try_into().unwrap(), None)),
                ty: &f.ty,
                visibility: &f.visibility,
                attributes: &f.attributes,
            }),
            Self::Unit => None,
        }
    }

    pub fn get_mut(&mut self, index: usize) -> Option<StructFieldMut<'_>> {
        match self {
            Self::Named(fields) => fields.get_mut(index).map(|f| StructFieldMut {
                name: TokenTree::Ident(f.name.clone()),
                ty: &mut f.field.ty,
                visibility: &mut f.field.visibility,
                attributes: &mut f.field.attributes,
            }),
            Self::Tuple(fields) => fields.get_mut(index).map(|f| StructFieldMut {
                name: TokenTree::Literal(Literal::Integer(index.try_into().unwrap(), None)),
                ty: &mut f.ty,
                visibility: &mut f.visibility,
                attributes: &mut f.attributes,
            }),
            Self::Unit => None,
        }
    }

    #[must_use]
    pub fn use_pattern<I>(&self, mut exprs: I) -> TokenStream
    where
        I: Iterator<Item = TokenStream>,
    {
        match self {
            Self::Named(fields) => Group::new(
                Delimiter::Brace,
                fields
                    .iter()
                    .map(|f| {
                        exprs.next().map_or_else(
                            || quote!((@ &f.name),),
                            |expr| quote!((@ &f.name): (@ expr),),
                        )
                    })
                    .collect::<TokenStream>(),
            )
            .to_token_stream(),
            Self::Tuple(fields) => {
                let mut fields_iter = fields.iter();
                let mut tt: TokenStream = exprs
                    .map(|expr| {
                        fields_iter.next().unwrap();
                        quote!((@ expr),)
                    })
                    .collect();

                tt.extend(
                    fields_iter
                        .enumerate()
                        .map(|(i, _)| quote!((@ Ident::new(&format!("_{i}"))),)),
                );

                Group::new(Delimiter::Parenthesis, tt).to_token_stream()
            }
            Self::Unit => TokenStream::new(),
        }
    }

    pub fn pop(&mut self) -> Option<()> {
        match self {
            Self::Named(fields) => fields.pop().map(|_| ()),
            Self::Tuple(fields) => fields.pop().map(|_| ()),
            Self::Unit => None,
        }
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn parse(stream: &mut impl Iterator<Item = TokenTree>) -> Self {
        let group = match stream.next() {
            Some(TokenTree::Group(group)) => group,
            Some(tt) if tt.is_punct(PunctChar::Semicolon) => return Self::Unit,
            t => panic!("Expected group of struct fields, found `{t:?}`"),
        };

        let (delimiter, stream) = group.decompose();
        let mut stream = stream.into_iter().peekable();

        match delimiter {
            Delimiter::Parenthesis => Self::Tuple(parse_attributed_fields_generic(
                &mut stream,
                UnnamedStructField::parse,
            )),
            Delimiter::Brace => Self::Named(parse_attributed_fields_generic(
                &mut stream,
                NamedStructField::parse,
            )),
            _ => panic!(
                "Expected struct fields to be in parentheses or braces, found `{delimiter:?}`"
            ),
        }
    }
}

pub struct StructDefinition {
    pub attributes: Vec<Attribute>,
    pub visibility: Visibility,
    pub name: Ident,
    pub generics: GenericsDefinition,
    pub fields: StructFields,
}

impl ItemDefinition for StructDefinition {
    fn name(&self) -> &Ident {
        &self.name
    }
    fn generics(&self) -> &GenericsDefinition {
        &self.generics
    }
    fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }
}

impl StructDefinition {
    pub fn parse(ts: &mut Peekable<impl Iterator<Item = TokenTree>>) -> Self {
        let prefix = ItemPrefix::parse(ts);

        Self::assemble(
            prefix,
            GenericsDefinition::parse_where_clauses(ts),
            StructFields::parse(ts),
        )
    }

    #[must_use]
    pub fn assemble(
        prefix: ItemPrefix,
        where_clauses: Vec<WhereClause>,
        fields: StructFields,
    ) -> Self {
        assert!(
            matches!(prefix.item_type, ItemType::Struct),
            "Expected struct definition, found {:?}",
            prefix.item_type
        );
        assert!(!prefix.constness, "Structs cannot be const");
        assert!(!prefix.unsafety, "Structs cannot be unsafe");
        assert!(!prefix.asyncness, "Structs cannot be async");

        Self {
            attributes: prefix.attributes,
            visibility: prefix.visibility,
            name: prefix.name,
            generics: GenericsDefinition::assemble(prefix.generic_params, where_clauses),
            fields,
        }
    }
}

impl ToTokens for &StructDefinition {
    fn to_tokens(self, ts: &mut TokenStream) {
        for attr in &self.attributes {
            attr.to_tokens(ts);
        }

        ts.extend(quote! {
            (@ &self.visibility) struct (@ &self.name) (@ self.generics.param_definition()) (@ &self.fields)
        });
    }
}

impl ToTokens for &StructFields {
    fn to_tokens(self, tokens: &mut TokenStream) {
        match self {
            StructFields::Named(fields) => {
                tokens.extend([TokenTree::Group(Group::new(
                    Delimiter::Brace,
                    fields
                        .iter()
                        .flat_map(|f| {
                            let mut ts = TokenStream::new();
                            f.field
                                .attributes
                                .iter()
                                .for_each(|attr| ts.extend(quote!((@ attr))));
                            ts.extend(
                                quote!((@ &f.field.visibility) (@ &f.name): (@ &f.field.ty),),
                            );
                            ts
                        })
                        .collect(),
                ))]);
            }
            StructFields::Tuple(fields) => {
                tokens.extend([
                    TokenTree::Group(Group::new(
                        Delimiter::Parenthesis,
                        fields
                            .iter()
                            .flat_map(|f| {
                                let mut ts = TokenStream::new();
                                f.attributes
                                    .iter()
                                    .for_each(|attr| ts.extend(quote!((@ attr))));
                                ts.extend(quote!((@ &f.visibility) (@ &f.ty),));
                                ts
                            })
                            .collect(),
                    )),
                    TokenTree::Punct(Punct::new(PunctChar::Semicolon, false)),
                ]);
            }
            StructFields::Unit => {
                tokens.extend([TokenTree::Punct(Punct::new(PunctChar::Semicolon, false))]);
            }
        }
    }
}
