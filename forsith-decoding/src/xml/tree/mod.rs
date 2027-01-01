use crate::xml::parser::XmlParser;
use forsith_proc::{TryUnwrapVariant, UnwrapVariant};
use forsith_shared::{
    error::Result,
    interner::{InternedString, StringInterner},
};

mod creation;
use creation::XmlTreeBuilder;

mod traversal;
pub use traversal::{XmlNode, XmlTag};

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct XmlRootNode<'i> {
    pub(crate) name: InternedString<'i>,
    pub(crate) attributes: Box<[XmlTreeNode<'i>]>,
}

#[derive(Debug, PartialEq, Eq, Clone, UnwrapVariant, TryUnwrapVariant)]
pub enum XmlTreeNode<'i> {
    Tag(XmlTagNode<'i>),
    Attribute(AttributeNode<'i>),
    Text(InternedString<'i>),
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct AttributeNode<'i> {
    key: InternedString<'i>,
    val: InternedString<'i>,
}
impl<'i> AttributeNode<'i> {
    pub const fn key(&self) -> InternedString<'i> {
        self.key
    }
    pub const fn val<'b>(&'b self) -> InternedString<'i> {
        self.val
    }
    pub(crate) const fn new(key: InternedString<'i>, val: InternedString<'i>) -> Self {
        Self { key, val }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct XmlTagNode<'i> {
    pub(crate) name: InternedString<'i>,
    pub(crate) attributes: usize,
    /// excluding attributes and the index of the next non-child node
    pub(crate) len: usize,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct XmlTree<'i> {
    pub(crate) root: XmlRootNode<'i>,
    pub(crate) root_subtree: Box<[XmlTreeNode<'i>]>,
}

impl<'i> XmlTree<'i> {
    pub(crate) fn parse(parser: &mut XmlParser, interner: &mut StringInterner<'i>) -> Result<Self> {
        XmlTreeBuilder::parse(parser, interner).map(std::convert::Into::into)
    }

    #[must_use]
    pub fn root(&self) -> XmlTag<'_, 'i> {
        self.root_tag()
    }
}
