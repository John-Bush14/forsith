use forsith_proc::{Deref, TryUnwrapVariant, UnwrapVariant};
use forsith_shared::interner::InternedString;

use crate::xml::tree::{AttributeNode, XmlTree, XmlTreeNode};

#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub struct XmlSubTree<'a, 'i>(&'a [XmlTreeNode<'i>]);
impl<'a, 'i> From<&'a [XmlTreeNode<'i>]> for XmlSubTree<'a, 'i> {
    fn from(slice: &'a [XmlTreeNode<'i>]) -> Self {
        Self(slice)
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Deref)]
pub struct XmlTag<'a, 'i> {
    name: InternedString<'i>,
    attributes: &'a [XmlTreeNode<'i>],
    #[deref]
    subtree: XmlSubTree<'a, 'i>,
}

impl<'i> XmlTag<'_, 'i> {
    #[must_use]
    pub const fn name(&self) -> InternedString<'i> {
        self.name
    }

    #[must_use]
    pub fn text(&self) -> Option<InternedString<'i>> {
        self.children()
            .next()
            .and_then(|t| t.try_unwrap_text().ok())
    }

    #[allow(clippy::missing_panics_doc)]
    pub fn attributes(&self) -> impl Iterator<Item = &AttributeNode<'i>> {
        self.attributes.iter().map(|a| match a {
            XmlTreeNode::Attribute(a) => a,
            _ => panic!("XmlTag's attributes contained non-attribute"),
        })
    }

    #[allow(clippy::needless_pass_by_value)]
    pub fn attribute<'b>(
        &'b self,
        key: impl PartialEq<InternedString<'i>>,
    ) -> Option<InternedString<'i>> {
        self.attributes()
            .find(|a| key == a.key())
            .map(AttributeNode::val)
    }

    #[must_use]
    #[allow(clippy::needless_pass_by_value)]
    pub fn find_attributes<'b, const N: usize>(
        &'b self,
        type_int: [impl PartialEq<InternedString<'i>>; N],
    ) -> [Option<InternedString<'i>>; N] {
        let mut result: [Option<InternedString<'i>>; N] = [const { None }; N];
        let mut found = 0;

        for attr in self.attributes() {
            if let Some((i, _)) = type_int.iter().enumerate().find(|(_, n)| **n == attr.key())
                && result[i].is_none()
            {
                result[i] = Some(attr.val());
                found += 1;
                if found == N {
                    break;
                }
            }
        }

        result
    }
}

impl<'i> XmlTree<'i> {
    fn root_subtree(&self) -> XmlSubTree<'_, 'i> {
        XmlSubTree::from(&*self.root_subtree)
    }

    pub(crate) fn root_tag(&self) -> XmlTag<'_, 'i> {
        XmlTag {
            name: self.root.name,
            attributes: &self.root.attributes,
            subtree: self.root_subtree(),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, UnwrapVariant, TryUnwrapVariant)]
pub enum XmlNode<'a, 'i> {
    Tag(XmlTag<'a, 'i>),
    Text(InternedString<'i>),
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct XmlChildren<'a, 'i> {
    tree: XmlSubTree<'a, 'i>,
    current: usize,
}

impl<'a, 'i> Iterator for XmlChildren<'a, 'i> {
    type Item = XmlNode<'a, 'i>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.current >= self.tree.0.len() {
            return None;
        }

        let node = match &self.tree.0[self.current] {
            XmlTreeNode::Text(text) => {
                self.current += 1;
                XmlNode::Text(*text)
            }
            XmlTreeNode::Tag(treetag) => {
                let tag = self.tree.child_tag(self.current);

                self.current += 1 + treetag.attributes + treetag.len;

                XmlNode::Tag(tag)
            }
            XmlTreeNode::Attribute(_) => {
                panic!("Unexpected attribute node in XmlChildren iterator")
            }
        };

        Some(node)
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct XmlDescendants<'a, 'i> {
    tree: XmlSubTree<'a, 'i>,
    current: usize,
}

impl<'a, 'i> Iterator for XmlDescendants<'a, 'i> {
    type Item = XmlNode<'a, 'i>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.current >= self.tree.0.len() {
            return None;
        }

        let node = match &self.tree.0[self.current] {
            XmlTreeNode::Tag(_) => {
                let tag = self.tree.child_tag(self.current);

                self.current += 1 + tag.attributes.len();

                XmlNode::Tag(tag)
            }
            XmlTreeNode::Text(text) => {
                self.current += 1;
                XmlNode::Text(*text)
            }
            XmlTreeNode::Attribute(_) => {
                panic!("Unexpected attribute node in XmlDescendants iterator")
            }
        };

        Some(node)
    }
}

impl<'a, 'i> XmlSubTree<'a, 'i> {
    pub const fn descendants(self) -> XmlDescendants<'a, 'i> {
        XmlDescendants {
            tree: self,
            current: 0,
        }
    }

    pub const fn children(self) -> XmlChildren<'a, 'i> {
        XmlChildren {
            tree: self,
            current: 0,
        }
    }

    pub fn find_child_tags<const N: usize, T: PartialEq<InternedString<'i>>>(
        self,
        names: &[T; N],
    ) -> [Option<XmlTag<'a, 'i>>; N] {
        let mut result: [Option<XmlTag<'a, 'i>>; N] = [const { None }; N];
        let mut found = 0;

        for node in self.children() {
            let XmlNode::Tag(tag) = node else {
                continue;
            };

            if let Some((i, _)) = names.iter().enumerate().find(|(_, n)| **n == tag.name())
                && result[i].is_none()
            {
                result[i] = Some(tag);
                found += 1;
                if found == N {
                    break;
                }
            }
        }

        result
    }

    pub fn find_child_tag(self, name: &str) -> Option<XmlTag<'a, 'i>> {
        let [t] = self.find_child_tags(&[name]);
        t
    }

    fn slice(self, start: usize, length: usize) -> &'a [XmlTreeNode<'i>] {
        &self.0[start..start + length]
    }
    fn subtree(self, start: usize, length: usize) -> Self {
        XmlSubTree(self.slice(start, length))
    }

    fn child_tag(self, index: usize) -> XmlTag<'a, 'i> {
        let XmlTreeNode::Tag(tag) = &self.0[index] else {
            panic!("tree.tag(index) called for index containing non-tag node")
        };

        let attributes = self.slice(index + 1, tag.attributes);

        let start = index + 1 + tag.attributes;
        let subtree = self.subtree(start, tag.len);

        XmlTag {
            name: tag.name,
            attributes,
            subtree,
        }
    }
}
