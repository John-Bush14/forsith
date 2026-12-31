use crate::{
    proc_macro::{
        Ident, TokenStream, items::{
            Attribute, AttributeMeta, FunctionDefinition, Indirection, ItemDefinition, TypeAliasDefinition, Visibility, generics_definition::GenericsDefinition,
        }, quote::ToTokens,
    }, quote,
};

impl ToTokens for &Visibility {
    fn to_tokens(self, ts: &mut TokenStream) {
        ts.extend(match self {
            Visibility::Public => quote! { pub },
            Visibility::SpecializedPublic(vis) => quote! { pub (@ vis) },
            Visibility::Private => TokenStream::new(),
        });
    }
}

impl Indirection {
    #[must_use]
    pub fn ptr_definition(&self) -> TokenStream {
        match self {
            Self::None => TokenStream::new(),
            Self::Constant => quote! { *const },
            Self::Mutable => quote! { *mut },
        }
    }

    #[must_use]
    pub fn wrap_type_ptr(&self, ty: TokenStream) -> TokenStream {
        match self {
            Self::None => ty,
            Self::Constant => quote! { *const (@ ty) },
            Self::Mutable => quote! { *mut (@ ty) },
        }
    }

    #[must_use]
    pub fn wrap_type_ref(&self, ty: TokenStream) -> TokenStream {
        match self {
            Self::None => ty,
            Self::Constant => quote! { &(@ ty) },
            Self::Mutable => quote! { &mut (@ ty) },
        }
    }

    #[must_use]
    pub fn ref_definition(&self) -> TokenStream {
        match self {
            Self::None => TokenStream::new(),
            Self::Constant => quote! { & },
            Self::Mutable => quote! { &mut },
        }
    }
}

impl ToTokens for &TypeAliasDefinition {
    fn to_tokens(self, ts: &mut TokenStream) {
        let generics = self.generics();

        ts.extend(quote! {
            (@ &self.visibility) type (@ self.name()) (@ generics.param_definition()) (@ generics.where_clause_definition()) = (@ &self.ty);
        });
    }
}

pub fn impl_item(
    item: &impl ItemDefinition,
    r#trait: Option<TokenStream>,
    body: TokenStream,
) -> TokenStream {
    let generics = item.generics();

    let r#trait = r#trait.map_or_default(|t| quote! { (@ t) for });

    quote! {
        impl (@ generics.param_definition()) (@ generics.where_clause_definition()) (@ r#trait) (@ item.name()) (@ generics.param_usage(None)) {
            (@ body)
        }
    }
}

impl ToTokens for &FunctionDefinition {
    fn to_tokens(self, ts: &mut TokenStream) {
        ts.extend(quote! {
            (@ &self.visibility) fn (@ &self.name) (@ self.generics.param_definition()) (@ self.params_def()) (@ self.return_def()) (@ self.generics.where_clause_definition()) (@ self.body_def())
        });
    }
}

impl FunctionDefinition {
    fn return_def(&self) -> TokenStream {
        self.ret_ty
            .as_ref()
            .map_or_else(TokenStream::new, |ret_ty| quote! { -> (@ ret_ty) })
    }

    fn body_def(&self) -> TokenStream {
        self.body
            .as_ref()
            .map_or_else(|| quote! {;}, |body| quote! {{ (@ body) }})
    }

    fn params_def(&self) -> TokenStream {
        let params = self
            .params
            .iter()
            .map(|param| {
                quote! { (@ &param.pattern): (@ &param.ty), }
            })
            .collect::<TokenStream>();

        quote! {
            ((@ self.self_param_def()) (@ params))
        }
    }

    fn self_param_def(&self) -> TokenStream {
        match self.self_param {
            Some(Indirection::None) => quote! { self },
            Some(Indirection::Constant) => quote! { &self },
            Some(Indirection::Mutable) => quote! { &mut self },
            _ => TokenStream::new(),
        }
    }

    /// produces the complete function signature, e.g. `fn my_function<T>(arg: T) -> T`.
    #[must_use]
    pub fn signature(&self) -> TokenStream {
        quote! {
            fn (@ &self.name) (@ self.generics.param_definition()) (@ self.params_def()) (@ self.return_def())
        }
    }

    #[must_use]
    pub fn unit_func(name: Ident) -> Self {
        Self {
            name,
            self_param: None,
            generics: GenericsDefinition::default(),
            params: Vec::new(),
            ret_ty: None,
            body: None,
            visibility: Visibility::Private,
            attributes: Vec::new(),
            constness: false,
            unsafety: false,
            asyncness: false,
        }
    }

    /// produces the complete function usage, e.g. `my_function::<T>(arg)`.
    #[must_use]
    pub fn usage(
        &self,
        arg_exprs: &[TokenStream],
        generic_exprs: Option<&[TokenStream]>,
    ) -> TokenStream {
        assert_eq!(
            self.params.len(),
            arg_exprs.len(),
            "Tried to make usage of func with incorrect amount of args"
        );

        let args = arg_exprs
            .iter()
            .cloned()
            .map(|arg| quote! {(@ arg),})
            .collect::<TokenStream>();

        quote! {
            (@ self.name.clone()) (@ self.generics.param_usage(generic_exprs)) ((@ args))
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
