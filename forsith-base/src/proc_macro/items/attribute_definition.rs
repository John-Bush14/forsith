use core::iter::Peekable;

use crate::{proc_macro::{Delimiter, Ident, Literal, PunctChar, TokenStream, TokenTree, items::{Attribute, AttributeMeta}, quote::ToTokens}, quote};

impl AttributeMeta {
    #[must_use]
    pub const fn args_or_value(&self) -> Option<&TokenStream> {
        match self {
            Self::List(group) => Some(group.stream()),
            Self::Value(value) => Some(value),
            Self::None => None,
        }
    }
}

impl ToTokens for &Attribute {
    fn to_tokens(self, ts: &mut TokenStream) {
        ts.extend(quote! (#[@ self.name]));
        self.meta.to_tokens(ts);
    }
}

impl ToTokens for &AttributeMeta {
    fn to_tokens(self, ts: &mut TokenStream) {
        match self {
            AttributeMeta::List(group) => group.to_tokens(ts),
            AttributeMeta::Value(value) => value.to_tokens(ts),
            AttributeMeta::None => (),
        }
    }
}

impl Attribute {
    #[must_use]
    pub fn doc_comment(text: &str) -> Self {
        Self::simple_value("doc", quote!((@ Literal::Str(text.to_string()))))
    }

    #[must_use]
    pub fn simple_value(name: &str, value: TokenStream) -> Self {
        Self {
            name: Ident::new(name),
            meta: AttributeMeta::Value(value),
        }
    }

    #[must_use]
    pub fn simple(name: &str) -> Self {
        Self {
            name: Ident::new(name),
            meta: AttributeMeta::None,
        }
    }

    #[must_use]
    pub fn simple_list(name: &str, args: TokenStream) -> Self {
        Self {
            name: Ident::new(name),
            meta: AttributeMeta::List(crate::proc_macro::Group::new(
                Delimiter::Parenthesis,
                args,
            )),
        }
    }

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
