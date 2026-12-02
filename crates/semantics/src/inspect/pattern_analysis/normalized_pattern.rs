use rustc_hash::{FxHashMap, FxHashSet};
use std::ops::Deref;
use std::slice;

use syntax::ast::Literal;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct TagId(String);

impl TagId {
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for TagId {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<String> for TagId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl Deref for TagId {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.as_str()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct TypeName(String);

impl TypeName {
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for TypeName {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<String> for TypeName {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl Deref for TypeName {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.as_str()
    }
}

pub(super) type Row = Vec<NormalizedPattern>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Constructor {
    pub(super) tag_id: TagId,
    pub(super) arity: usize,
}

pub(super) struct Union {
    constructors: Vec<Constructor>,
    tags: FxHashSet<TagId>,
}

impl Union {
    pub(super) fn contains_tag(&self, tag: &TagId) -> bool {
        self.tags.contains(tag)
    }

    pub(super) fn insert(&mut self, index: usize, constructor: Constructor) {
        self.tags.insert(constructor.tag_id.clone());
        self.constructors.insert(index, constructor);
    }
}

impl From<Vec<Constructor>> for Union {
    fn from(constructors: Vec<Constructor>) -> Self {
        let tags = constructors
            .iter()
            .map(|constructor| constructor.tag_id.clone())
            .collect();
        Self { constructors, tags }
    }
}

impl Deref for Union {
    type Target = [Constructor];

    fn deref(&self) -> &Self::Target {
        &self.constructors
    }
}

impl<'a> IntoIterator for &'a Union {
    type Item = &'a Constructor;
    type IntoIter = slice::Iter<'a, Constructor>;

    fn into_iter(self) -> Self::IntoIter {
        self.constructors.iter()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum NormalizedPattern {
    Wildcard,
    Literal(Literal),
    UnevaluatedConst(String),
    Constructor {
        type_name: TypeName,
        tag: TagId,
        args: Vec<NormalizedPattern>,
    },
}

pub(super) type UnionTable = FxHashMap<TypeName, Union>;

pub(super) const INTERFACE_UNKNOWN_TAG: &str = "__interface_unknown__";
