use crate::{
    proc_macro::{TokenStream, items::TypeAliasDefinition, quote::ToTokens},
    quote,
};

impl ToTokens for TypeAliasDefinition {
    fn to_tokens(self, ts: &mut TokenStream) {
        self.visibility.to_tokens(ts);
        ts.extend(quote! {
            type (@ self.name ) ( @ self.generics.param_definition() ) ( @ self.generics.where_clause_definition() ) = ( @ self.ty ) ;
        });
    }
}
