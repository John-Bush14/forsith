use crate::alloc::{string::ToString, vec::Vec};
use crate::proc_macro::items::AttributeMeta;
use crate::proc_macro::items::enum_definition::EnumDefinition;
use crate::proc_macro::items::struct_definition::{StructDefinition, StructFields};
use crate::proc_macro::{
    Delimiter, PunctChar, TokenStream, TokenTree,
    items::{Attribute, GenericsDefinition, ItemPrefix, ItemType, Visibility},
};
use core::iter::{Peekable, once};

impl Attribute {
    pub fn parse_all(
        stream: &mut Peekable<impl Iterator<Item = TokenTree>>,
        attributes: &mut Vec<Self>,
    ) {
        while stream.peek().is_some_and(|tt| tt.is_punct(PunctChar::Hash)) {
            attributes.push(Self::parse(stream));
        }
    }

    pub fn parse(stream: &mut impl Iterator<Item = TokenTree>) -> Self {
        assert!(
            matches!(stream.next(), Some(TokenTree::Punct(punct)) if punct.char() == PunctChar::Hash),
            "Tried to parse attribute, but first token was not `#`"
        );

        let mut att_ts = stream
            .next()
            .expect("Expected attribute after `#`")
            .delimited_group(Delimiter::Bracket)
            .expect("Expected group after `#`")
            .take_stream()
            .into_iter();

        let name = att_ts
            .next()
            .expect("Expected attribute name after `#`")
            .ident()
            .expect("Expected identifier as attribute name");

        let meta = match att_ts.next() {
            None => AttributeMeta::None,
            Some(TokenTree::Group(group)) => AttributeMeta::List(group),
            Some(TokenTree::Punct(p)) if p.char() == PunctChar::Equal => {
                AttributeMeta::Value(att_ts.collect())
            }
            Some(tt) => panic!("Unexpected token after attribute name: {tt:?}"),
        };

        Self { name, meta }
    }
}

impl Visibility {
    pub fn parse(stream: &mut Peekable<impl Iterator<Item = TokenTree>>) -> Self {
        assert!(
            matches!(stream.next(), Some(TokenTree::Ident(ident)) if ident.to_string() == "pub"),
            "Tried to parse visibility, but first token was not `pub`"
        );

        if stream
            .peek()
            .is_some_and(|tt| tt.is_group(Delimiter::Parenthesis))
        {
            let group = stream.next().unwrap().group().unwrap();

            Self::SpecializedPublic(group.take_stream())
        } else {
            Self::Public
        }
    }

    pub fn parse_or_default(input: &mut Peekable<impl Iterator<Item = TokenTree>>) -> Self {
        if input.peek().is_some_and(|tt| tt.is_ident("pub")) {
            Self::parse(input)
        } else {
            Self::Private
        }
    }
}

pub fn parse_attributed_fields_generic<F, I, P>(stream: &mut Peekable<I>, parse: P) -> Vec<F>
where
    I: Iterator<Item = TokenTree>,
    P: Fn(&mut Peekable<I>, Vec<Attribute>) -> F,
{
    let mut attributes = Vec::new();
    let mut fields = Vec::new();

    while let Some(tt) = stream.peek() {
        if tt.is_punct(PunctChar::Hash) {
            attributes.push(Attribute::parse(stream));
            continue;
        }

        fields.push(parse(stream, core::mem::take(&mut attributes)));
    }

    fields
}

impl ItemPrefix {
    pub fn parse(input: &mut Peekable<impl Iterator<Item = TokenTree>>) -> Self {
        let mut attributes = Vec::new();
        let mut visibility = Visibility::Private;
        let mut constness = false;
        let mut unsafety = false;
        let mut asyncness = false;

        while let Some(token) = input.peek() {
            match token {
                tt if tt.is_punct(PunctChar::Hash) => {
                    attributes.push(Attribute::parse(input));
                }
                tt if tt.is_ident("pub") => {
                    visibility = Visibility::parse(input);
                }
                tt if tt.is_ident("const") => constness = true,
                tt if tt.is_ident("unsafe") => unsafety = true,
                tt if tt.is_ident("async") => asyncness = true,
                TokenTree::Ident(_) => {
                    let item_type = input.next().unwrap().ident().unwrap();

                    let item_type = match item_type.to_string().as_str() {
                        "struct" => ItemType::Struct,
                        "enum" => ItemType::Enum,
                        _ => unimplemented!("Item type `{}` is not supported yet", item_type),
                    };

                    let name = input
                        .next()
                        .expect("Expected item name after item type")
                        .ident()
                        .expect("Expected identifier as item name");

                    let generic_params = GenericsDefinition::parse_params(input);

                    return Self {
                        attributes,
                        visibility,
                        constness,
                        unsafety,
                        asyncness,
                        name,
                        generic_params,
                        item_type,
                    };
                }
                tt => panic!("Expected item type after attributes and modifiers, found `{tt:?}`"),
            }
        }

        panic!("Expected item type after attributes and modifiers, found None");
    }
}

pub fn parse_type_until(
    input: &mut Peekable<impl Iterator<Item = TokenTree>>,
    mut stop_condition: impl FnMut(&TokenTree) -> bool,
    consume_last: bool,
) -> TokenStream {
    let mut ty_tokens = TokenStream::new();
    let mut nested = 0u32;

    while let Some(tt) = input.peek() {
        if nested == 0 && stop_condition(tt) {
            break;
        }

        if tt.is_punct(PunctChar::LessThan) {
            nested += 1;
        } else if tt.is_punct(PunctChar::GreaterThan) {
            nested -= 1;
        }

        ty_tokens.extend(once(input.next().unwrap()));
    }

    if consume_last {
        let _ = input.next();
    }

    ty_tokens
}

pub enum DeriveInput {
    Struct(StructDefinition),
    Enum(EnumDefinition),
}

#[must_use]
pub fn parse_derive_input(input: TokenStream) -> DeriveInput {
    let stream = &mut input.into_iter().peekable();

    let item_prefix = ItemPrefix::parse(stream);

    match item_prefix.item_type {
        ItemType::Struct => DeriveInput::Struct(StructDefinition::assemble(
            item_prefix,
            GenericsDefinition::parse_where_clauses(stream),
            StructFields::parse(stream),
        )),
        ItemType::Enum => DeriveInput::Enum(EnumDefinition::assemble(
            item_prefix,
            GenericsDefinition::parse_where_clauses(stream),
            EnumDefinition::parse_variants(stream),
        )),
        item_type => unimplemented!("Item type `{item_type:?}` is not supported yet"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quote;

    #[test]
    fn parses_public_struct_with_generics() {
        let input = quote! { pub struct Example<T> where T: Clone (pub T, bool) };
        let mut iter = input.into_iter().peekable();
        let definition = StructDefinition::parse(&mut iter);

        assert_eq!(definition.name.to_string(), "Example");
        assert!(matches!(definition.visibility, Visibility::Public));
        assert_eq!(definition.fields.len(), 2);
        assert!(matches!(
            definition.fields.get(0).unwrap().visibility,
            Visibility::Public
        ));
        assert!(matches!(
            definition.fields.get(1).unwrap().visibility,
            Visibility::Private
        ));
    }

    #[test]
    fn parses_enum_variants_and_discriminants() {
        let input = quote! { enum Example { A(u8), B, C = 0usize } };
        let mut iter = input.into_iter().peekable();
        let definition = EnumDefinition::parse(&mut iter);

        assert_eq!(definition.name.to_string(), "Example");
        assert_eq!(definition.variants.len(), 3);
        assert_eq!(definition.variants[0].fields.len(), 1);
        assert!(definition.variants[1].fields.is_empty());
        assert!(definition.variants[2].discriminant.is_some());
    }
}
