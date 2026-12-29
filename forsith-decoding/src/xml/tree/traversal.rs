use forsith_proc::Deref;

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
    name: &'i str,
    attributes: &'a [XmlTreeNode<'i>],
    #[deref]
    subtree: XmlSubTree<'a, 'i>,
}

impl<'i> XmlTag<'_, 'i> {
    pub const fn name(&self) -> &'i str {
        self.name
    }

    pub fn attributes(&self) -> impl Iterator<Item = &AttributeNode<'i>> {
        self.attributes.iter().map(|a| match a {
            XmlTreeNode::Attribute(a) => a,
            _ => panic!("XmlTag's attributes contained non-attribute"),
        })
    }

    pub fn attribute<'b>(&'b self, key: &'i str) -> Option<&'i str> {
        self.attributes()
            .find(|a| a.key() == key)
            .map(AttributeNode::val)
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

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum XmlNode<'a, 'i> {
    Tag(XmlTag<'a, 'i>),
    Text(&'i str),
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
                XmlNode::Text(text)
            }
            XmlTreeNode::Tag(treetag) => {
                let tag = self.tree.tag(self.current);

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
                let tag = self.tree.tag(self.current);

                self.current += 1 + tag.attributes.len();

                XmlNode::Tag(tag)
            }
            XmlTreeNode::Text(text) => {
                self.current += 1;
                XmlNode::Text(text)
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

    fn slice(self, start: usize, length: usize) -> &'a [XmlTreeNode<'i>] {
        &self.0[start..start + length]
    }
    fn subtree(self, start: usize, length: usize) -> Self {
        XmlSubTree(self.slice(start, length))
    }

    fn tag(self, index: usize) -> XmlTag<'a, 'i> {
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
