use forsith_base::proc_macro::{
    Delimiter, Group, Ident, Literal, PunctChar, TokenStream,
    TokenTree::{self},
};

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

    let result: String = stream.into_iter().map(tt_to_string).collect();

    TokenTree::Ident(Ident::new(&result))
}

fn tt_to_string(tt: TokenTree) -> String {
    match tt {
        TokenTree::Ident(ident) => ident.to_string(),
        TokenTree::Punct(punct) => punct.to_string(),
        TokenTree::Literal(literal) => match literal {
            Literal::Str(s) => s,
            _ => literal.to_string(),
        },
        TokenTree::Group(group) => match group.delimiter() {
            Delimiter::None => group.take_stream().into_iter().map(tt_to_string).collect(),
            _ => panic!("Cannot convert group with delimiter to string"),
        },
    }
}

pub fn paste(input: TokenStream) -> TokenStream {
    input.into_iter().map(expand_token_tree).collect()
}
