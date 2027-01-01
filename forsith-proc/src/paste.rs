use std::{fmt::{Display, Write}, ops::Deref};

use forsith_base::{
    casing::{AsCamelCase, AsKebabCase, AsPascalCase, AsSnakeCase, AsTitleCase, AsTrainCase, AsUpperKebabCase, AsUpperSnakeCase}, proc_macro::{
        Delimiter, Group, Ident, Literal, PunctChar, TokenStream,
        TokenTree::{self},
    },
};

pub fn paste(input: TokenStream) -> TokenStream {
    input.into_iter().map(expand_token_tree).collect()
}

pub fn expand_token_tree(tt: TokenTree) -> TokenTree {
    let TokenTree::Group(group) = tt else {
        return tt;
    };

    let stream = group.stream();
    if group.delimiter != Delimiter::Bracket
        || !stream[0].is_punct(PunctChar::LessThan)
        || !stream[stream.len() - 1].is_punct(PunctChar::GreaterThan)
    {
        let delimiter = group.delimiter;
        let expanded_stream = group
            .take_stream()
            .into_iter()
            .map(expand_token_tree)
            .collect();

        return TokenTree::Group(Group::new(delimiter, expanded_stream));
    }

    let mut stream = group.take_stream().into_iter();
    stream.next();
    let len = stream.len();
    let stream = stream.take(len - 1);

    let result = paste_token_stream(stream);

    TokenTree::Ident(Ident::new(&result))
}

fn paste_token_stream(ts: impl Iterator<Item = TokenTree>) -> String {
    let mut ts = ts.peekable();
    let mut s = String::new();

    while let Some(tt) = ts.next() {
        let result = AsString(&tt);

        if let Some(TokenTree::Punct(p)) = ts.peek()
            && p.char() == PunctChar::Colon
        {
            let Some(p) = ts.next() else { unreachable!() };

            if let Some(TokenTree::Ident(casing)) = ts.peek()
                && let Some(res) = try_write_changed_casing(&result.to_string(), casing, &mut s)
            {
                res.unwrap();
                ts.next();
            } else {
                write!(s, "{result}{}", AsString(&p)).unwrap();
            }
        } else {
            write!(s, "{result}").unwrap();
        }
    }

    s
}

fn try_write_changed_casing(
    s: &str,
    casing: &Ident,
    mut w: impl Write,
) -> Option<Result<(), std::fmt::Error>> {
    match &**casing {
        "snake" => Some(write!(w, "{}", AsSnakeCase(s))),
        "upper_snake" => Some(write!(w, "{}", AsUpperSnakeCase(s))),
        "pascal" => Some(write!(w, "{}", AsPascalCase(s))),
        "camel" => Some(write!(w, "{}", AsCamelCase(s))),
        "kebab" => Some(write!(w, "{}", AsKebabCase(s))),
        "upper_kebab" => Some(write!(w, "{}", AsUpperKebabCase(s))),
        "train" => Some(write!(w, "{}", AsTrainCase(s))),
        "title" => Some(write!(w, "{}", AsTitleCase(s))),
        _ => None,
    }
}

struct AsString<'a>(pub &'a TokenTree);

impl Display for AsString<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            TokenTree::Ident(ident) => write!(f, "{ident}"),
            TokenTree::Punct(punct) => write!(f, "{punct}"),
            TokenTree::Literal(literal) => match literal {
                Literal::Str(s) => write!(f, "{s}"),
                _ => write!(f, "{literal}"),
            },
            TokenTree::Group(group) => match group.delimiter() {
                Delimiter::None => group
                    .stream()
                    .iter()
                    .try_for_each(|tt| write!(f, "{}", AsString(tt))),
                _ => panic!("Cannot convert group with delimiter to string"),
            },
        }
    }
}
