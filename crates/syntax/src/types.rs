use rustc_hash::{FxHashMap, FxHashSet};
use std::borrow::Borrow;
use std::hash::{Hash, Hasher};
use std::mem;
use std::slice;
use std::sync::Arc;

use ecow::EcoString;

use crate::ast::{Generic, VariantFields};
use crate::program::{
    Definition, DefinitionBody, PRELUDE_PACKAGE_ID, is_go_import, strip_go_prefix,
};
use fmt::Formatter;
use std::fmt;
use std::fmt::Display;
use std::ops::Deref;

/// Dot-qualified identifier for a named type, method, value, or variant.
///
/// Wraps the qualified name (`"main.Point.sum"`, `"prelude.Option"`,
/// `"go:net/http.Handler"`) as a single `EcoString` and exposes structured
/// accessors. Centralizes the join/split logic that used to live in ad-hoc
/// `format!("{}.{}", ..)` and `split_once('.')` call sites.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Symbol(EcoString);

impl Symbol {
    /// Joins a package id and a local (possibly multi-segment) name.
    ///
    /// `Symbol::from_parts("main", "Point.sum")` → `"main.Point.sum"`.
    pub fn from_parts(package: &str, local: &str) -> Self {
        // Build straight into the EcoString: results up to its 15-byte inline
        // limit never touch the heap, and longer ones allocate once instead of
        // twice (a temporary `String` plus the `EcoString` copy).
        let mut s = EcoString::with_capacity(package.len() + 1 + local.len());
        s.push_str(package);
        s.push('.');
        s.push_str(local);
        Self(s)
    }

    /// Appends an additional dot-segment to an already-qualified symbol.
    ///
    /// `Symbol::from_raw("main.Shape").with_segment("Circle")` →
    /// `"main.Shape.Circle"`.
    pub fn with_segment(&self, segment: &str) -> Self {
        let mut s = EcoString::with_capacity(self.0.len() + 1 + segment.len());
        s.push_str(&self.0);
        s.push('.');
        s.push_str(segment);
        Self(s)
    }

    /// Wraps an already-constructed qualified string. Prefer `from_parts`
    /// when the package id and local name are available separately.
    pub fn from_raw(qualified: impl Into<EcoString>) -> Self {
        Self(qualified.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn as_eco(&self) -> &EcoString {
        &self.0
    }

    /// Last dot-separated segment. `"main.Point.sum"` → `"sum"`.
    pub fn last_segment(&self) -> &str {
        self.0.rsplit('.').next().unwrap_or(&self.0)
    }

    /// Strips the last dot-separated segment. `"main.Point.sum"` → `"main.Point"`.
    /// Returns `None` if the symbol has no dot.
    pub fn without_last_segment(&self) -> Option<&str> {
        self.0.rsplit_once('.').map(|(rest, _)| rest)
    }
}

impl Borrow<str> for Symbol {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for Symbol {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Deref for Symbol {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl From<&Symbol> for EcoString {
    fn from(s: &Symbol) -> Self {
        s.0.clone()
    }
}

impl Display for Symbol {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl From<Symbol> for EcoString {
    fn from(s: Symbol) -> Self {
        s.0
    }
}

impl PartialEq<str> for Symbol {
    fn eq(&self, other: &str) -> bool {
        self.0.as_str() == other
    }
}

impl PartialEq<&str> for Symbol {
    fn eq(&self, other: &&str) -> bool {
        self.0.as_str() == *other
    }
}

/// Extract the unqualified name from a dot-qualified identifier.
///
/// `"prelude.Option"` → `"Option"`, `"**nominal.int"` → `"int"`, `"foo"` → `"foo"`
pub fn unqualified_name(id: &str) -> &str {
    id.rsplit('.').next().unwrap_or(id)
}

pub const SELF_TYPE_NAME: &str = "Self";

/// Resolve the package of a qualified ID. For `go:` IDs containing `/`,
/// does a longest-prefix match against known packages to disambiguate paths
/// whose package segment contains dots (e.g. `gopkg.in/yaml.v3`). Otherwise
/// splits on the first dot. Returns `None` when the id has no dot and is
/// not a registered `go:` package.
pub fn package_for_qualified_name(
    id: &str,
    mut contains_package: impl FnMut(&str) -> bool,
) -> Option<&str> {
    if !is_go_import(id) || !id.contains('/') {
        return id.split_once('.').map(|(m, _)| m);
    }

    let mut end = id.len();
    while let Some(separator) = id[..end].rfind('.') {
        let candidate = &id[..separator];
        if contains_package(candidate) {
            return Some(candidate);
        }
        end = separator;
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeKind {
    Range,
    RangeInclusive,
    RangeFrom,
    RangeTo,
    RangeToInclusive,
}

impl RangeKind {
    pub fn of(ty: &Type) -> Option<Self> {
        match ty.get_qualified_id()? {
            "prelude.Range" => Some(Self::Range),
            "prelude.RangeInclusive" => Some(Self::RangeInclusive),
            "prelude.RangeFrom" => Some(Self::RangeFrom),
            "prelude.RangeTo" => Some(Self::RangeTo),
            "prelude.RangeToInclusive" => Some(Self::RangeToInclusive),
            _ => None,
        }
    }

    pub fn has_start(self) -> bool {
        matches!(self, Self::Range | Self::RangeInclusive | Self::RangeFrom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IterableKind {
    String,
    Slice,
    EnumeratedSlice,
    Channel,
    Array,
    Map,
    Seq,
    Seq2,
    Range(RangeKind),
    NotIterable,
}

impl IterableKind {
    pub fn of(ty: &Type) -> Option<Self> {
        if let Some(range) = RangeKind::of(ty) {
            return Some(Self::Range(range));
        }
        Some(match ty {
            Type::Simple(SimpleKind::String) => Self::String,
            Type::Array { .. } => Self::Array,
            Type::Compound { kind, .. } => match kind {
                CompoundKind::Slice => Self::Slice,
                CompoundKind::EnumeratedSlice => Self::EnumeratedSlice,
                CompoundKind::Channel | CompoundKind::Receiver => Self::Channel,
                CompoundKind::Map => Self::Map,
                _ => Self::NotIterable,
            },
            Type::Simple(_) | Type::Nominal { .. } | Type::ImportNamespace(_) => Self::NotIterable,
            _ => return None,
        })
    }

    pub fn yields_key_value(self) -> bool {
        matches!(self, Self::Map | Self::EnumeratedSlice | Self::Seq2)
    }
}

pub fn peel_to_range_type<'d, F>(ty: &Type, lookup: F) -> Option<Type>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let peeled = unalias(ty, lookup);
    RangeKind::of(&peeled).is_some().then_some(peeled)
}

/// A `Ref` stays a `Ref`: a predicate calls `pointee` to look behind it.
#[derive(Debug, Clone, PartialEq)]
pub struct Unaliased(Type);

pub fn unaliased<'d, F>(ty: &Type, lookup: F) -> Unaliased
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    Unaliased(unalias(ty, lookup))
}

impl Unaliased {
    pub fn ty(&self) -> &Type {
        &self.0
    }

    pub fn into_type(self) -> Type {
        self.0
    }

    pub fn compound_kind(&self) -> Option<CompoundKind> {
        self.0.as_compound().map(|(kind, _)| kind)
    }

    pub fn as_simple(&self) -> Option<SimpleKind> {
        self.0.as_simple()
    }

    pub fn is_simple(&self, kind: SimpleKind) -> bool {
        self.as_simple() == Some(kind)
    }

    pub fn is_array(&self) -> bool {
        matches!(self.0, Type::Array { .. })
    }

    pub fn as_compound(&self) -> Option<(CompoundKind, &[Type])> {
        self.0.as_compound()
    }

    pub fn is_native(&self, kind: CompoundKind) -> bool {
        self.0.is_native(kind)
    }

    pub fn is_string(&self) -> bool {
        self.0.is_string()
    }

    pub fn is_boolean(&self) -> bool {
        self.0.is_boolean()
    }

    pub fn is_numeric(&self) -> bool {
        self.0.is_numeric()
    }

    pub fn is_float(&self) -> bool {
        self.0.is_float()
    }

    pub fn is_complex(&self) -> bool {
        self.0.is_complex()
    }

    pub fn is_rune(&self) -> bool {
        self.0.is_rune()
    }

    pub fn is_slice(&self) -> bool {
        self.0.is_slice()
    }

    pub fn is_map(&self) -> bool {
        self.0.is_map()
    }

    pub fn is_channel(&self) -> bool {
        self.0.is_channel()
    }

    pub fn is_ref(&self) -> bool {
        self.0.is_ref()
    }

    pub fn is_option(&self) -> bool {
        self.0.is_option()
    }

    pub fn is_result(&self) -> bool {
        self.0.is_result()
    }

    pub fn is_partial(&self) -> bool {
        self.0.is_partial()
    }

    pub fn is_tuple(&self) -> bool {
        self.0.is_tuple()
    }

    pub fn is_unit(&self) -> bool {
        self.0.is_unit()
    }

    pub fn is_value_and_bool(&self) -> bool {
        self.0.is_value_and_bool()
    }

    pub fn range_kind(&self) -> Option<RangeKind> {
        RangeKind::of(&self.0)
    }

    pub fn pointee<'d, F>(&self, lookup: F) -> Option<Unaliased>
    where
        F: Fn(&str) -> Option<&'d Definition>,
    {
        match self.0.as_compound()? {
            (CompoundKind::Ref, [inner]) => Some(unaliased(inner, lookup)),
            _ => None,
        }
    }
}

/// Gives out no `&str`, so no code can decide a type property by its spelling.
#[derive(Debug, Clone, Copy)]
pub struct DisplayName<'a>(&'a str);

impl Display for DisplayName<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// Type parameter name -> concrete type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubstitutionMap(Vec<(EcoString, Type)>);

impl SubstitutionMap {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, name: &str) -> Option<&Type> {
        self.0
            .iter()
            .find_map(|(candidate, ty)| (candidate == name).then_some(ty))
    }

    pub fn insert(&mut self, name: EcoString, ty: Type) -> Option<Type> {
        if let Some((_, existing)) = self.0.iter_mut().find(|(candidate, _)| candidate == &name) {
            return Some(mem::replace(existing, ty));
        }
        self.0.push((name, ty));
        None
    }

    fn keys(&self) -> impl Iterator<Item = &EcoString> {
        self.0.iter().map(|(name, _)| name)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&EcoString, &Type)> {
        self.0.iter().map(|(name, ty)| (name, ty))
    }

    pub fn types(&self) -> impl ExactSizeIterator<Item = &Type> + Clone {
        self.0.iter().map(|(_, ty)| ty)
    }

    pub fn types_mut(&mut self) -> impl Iterator<Item = &mut Type> {
        self.0.iter_mut().map(|(_, ty)| ty)
    }
}

impl FromIterator<(EcoString, Type)> for SubstitutionMap {
    fn from_iter<T: IntoIterator<Item = (EcoString, Type)>>(iter: T) -> Self {
        let mut map = Self::default();
        for (name, ty) in iter {
            map.insert(name, ty);
        }
        map
    }
}

/// Build a substitution map from a list of generics and their type arguments,
/// pairing each generic's name with the type at the same position.
pub fn build_substitution_map(generics: &[Generic], type_args: &[Type]) -> SubstitutionMap {
    generics
        .iter()
        .zip(type_args.iter())
        .map(|(g, t)| (g.name.clone(), t.clone()))
        .collect()
}

pub fn build_named_substitution_map<'a>(
    names: &[EcoString],
    type_args: impl IntoIterator<Item = &'a Type>,
) -> SubstitutionMap {
    names
        .iter()
        .zip(type_args)
        .map(|(name, ty)| (name.clone(), ty.clone()))
        .collect()
}

pub fn type_args_match_params<'a>(
    args: &[Type],
    params: impl ExactSizeIterator<Item = &'a EcoString>,
) -> bool {
    args.len() == params.len()
        && args
            .iter()
            .zip(params)
            .all(|(arg, param)| matches!(arg, Type::Parameter(name) if name == param))
}

pub fn substitute(ty: &Type, map: &SubstitutionMap) -> Type {
    if map.is_empty() {
        return ty.clone();
    }
    match ty {
        Type::Parameter(name) => map.get(name).cloned().unwrap_or_else(|| ty.clone()),
        Type::Nominal {
            id,
            params,
            writable,
        } => Type::Nominal {
            id: id.clone(),
            params: params.iter().map(|p| substitute(p, map)).collect(),
            writable: *writable,
        },
        Type::Function(f) => f.rebuild(
            f.params
                .iter()
                .map(|param| param.with_type(substitute(&param.ty, map)))
                .collect(),
            f.bounds
                .iter()
                .map(|b| Bound {
                    param_name: b.param_name.clone(),
                    generic: substitute(&b.generic, map),
                    ty: substitute(&b.ty, map),
                })
                .collect(),
            Box::new(substitute(&f.return_type, map)),
        ),
        Type::Var { .. } | Type::Uninferred | Type::Ignored | Type::Error(_) => ty.clone(),
        Type::Forall { vars, body } => {
            let has_overlap = map.keys().any(|k| vars.contains(k));
            let substituted_body = if has_overlap {
                let filtered_map: SubstitutionMap = map
                    .iter()
                    .filter(|(k, _)| !vars.contains(*k))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                substitute(body, &filtered_map)
            } else {
                substitute(body, map)
            };
            Type::Forall {
                vars: vars.clone(),
                body: Box::new(substituted_body),
            }
        }
        Type::Tuple(elements) => Type::Tuple(elements.iter().map(|e| substitute(e, map)).collect()),
        Type::Array { length, element } => Type::Array {
            length: *length,
            element: Box::new(substitute(element, map)),
        },
        Type::Compound {
            kind,
            args,
            writable,
        } => Type::qualified_compound(
            *kind,
            args.iter().map(|a| substitute(a, map)).collect(),
            *writable,
        ),
        Type::Simple(_) | Type::Never | Type::ImportNamespace(_) | Type::ReceiverPlaceholder => {
            ty.clone()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Bound {
    pub param_name: EcoString,
    pub generic: Type,
    pub ty: Type,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FunctionParameter {
    pub ty: Type,
    pub name: Option<EcoString>,
}

impl FunctionParameter {
    pub fn new(ty: Type) -> Self {
        Self { ty, name: None }
    }

    pub fn named(ty: Type, name: Option<EcoString>) -> Self {
        Self { ty, name }
    }

    pub fn with_type(&self, ty: Type) -> Self {
        Self {
            ty,
            name: self.name.clone(),
        }
    }
}

#[derive(Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FunctionType {
    pub params: Vec<FunctionParameter>,
    pub bounds: Vec<Bound>,
    pub return_type: Box<Type>,
}

impl PartialEq for FunctionType {
    fn eq(&self, other: &Self) -> bool {
        self.params.len() == other.params.len()
            && self
                .params
                .iter()
                .zip(&other.params)
                .all(|(left, right)| left.ty == right.ty)
            && self.bounds == other.bounds
            && self.return_type == other.return_type
    }
}

impl FunctionType {
    pub fn remove_receiver(&mut self) -> Type {
        self.params.remove(0).ty
    }

    pub fn without_receiver(&self) -> Type {
        let mut stripped = self.clone();
        if !stripped.params.is_empty() {
            stripped.remove_receiver();
        }
        Type::Function(Arc::new(stripped))
    }

    pub fn rebuild(
        &self,
        params: Vec<FunctionParameter>,
        bounds: Vec<Bound>,
        return_type: Box<Type>,
    ) -> Type {
        Type::function(params, bounds, return_type)
    }
}

/// A unique handle identifying an inference variable in a checker's type environment.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TypeVarId(u32);

impl TypeVarId {
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    pub const fn index(self) -> u32 {
        self.0
    }
}

impl fmt::Debug for TypeVarId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ErrorReported(());

impl ErrorReported {
    #[doc(hidden)]
    pub fn unchecked() -> Self {
        Self(())
    }
}

#[derive(Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Type {
    Simple(SimpleKind),

    Compound {
        kind: CompoundKind,
        args: TypeList,
        /// Write permission through this reference. Only `Slice`, `Map`,
        /// and `Ref` can carry it.
        writable: bool,
    },

    Nominal {
        id: Symbol,
        params: TypeList,
        writable: bool,
    },

    /// Package namespace handle. Produced by imports (e.g. `import http "net/http"`
    /// produces an `ImportNamespace("go:net/http")` on the local identifier).
    /// Dot-access on this type resolves to the package's exports.
    ImportNamespace(EcoString),

    Function(Arc<FunctionType>),

    /// Type variable handle. Binding state lives in a `TypeEnv` owned by the
    /// checker; the inline `hint` is display metadata set at allocation time
    /// so `Display`/`Debug` work without env access.
    Var {
        id: TypeVarId,
        hint: Option<EcoString>,
    },

    /// Placeholder on syntax that has not entered type inference yet.
    Uninferred,

    /// Expected type for an expression whose value is intentionally discarded.
    Ignored,

    Forall {
        vars: Vec<EcoString>,
        body: Box<Type>,
    },

    Parameter(EcoString),

    Never,

    Tuple(Vec<Type>),

    /// Fixed-size array `Array<T, N>`, lowered to Go `[N]T`. The length is part
    /// of the type, so different-length arrays never unify.
    Array {
        length: u64,
        element: Box<Type>,
    },

    /// Poison type returned after an error has been reported.
    /// Unifies with everything silently, preventing cascading diagnostics.
    Error(ErrorReported),

    /// Sentinel occupying the receiver slot of an interface method type.
    /// Unifies silently so an implementing type's receiver does not conflict
    /// with the abstract method shape. Previously encoded as
    /// `Constructor { id: "**nominal.__receiver__" }`.
    ReceiverPlaceholder,
}

#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct TypeList(Option<Arc<[Type]>>);

impl TypeList {
    pub const fn new() -> Self {
        Self(None)
    }

    pub fn as_slice(&self) -> &[Type] {
        self.0.as_deref().unwrap_or_default()
    }
}

impl Deref for TypeList {
    type Target = [Type];

    fn deref(&self) -> &[Type] {
        self.as_slice()
    }
}

impl fmt::Debug for TypeList {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.as_slice().fmt(f)
    }
}

impl From<Vec<Type>> for TypeList {
    fn from(items: Vec<Type>) -> Self {
        Self((!items.is_empty()).then(|| Arc::from(items)))
    }
}

impl From<&[Type]> for TypeList {
    fn from(items: &[Type]) -> Self {
        Self((!items.is_empty()).then(|| Arc::from(items)))
    }
}

impl FromIterator<Type> for TypeList {
    fn from_iter<I: IntoIterator<Item = Type>>(iter: I) -> Self {
        Self::from(iter.into_iter().collect::<Vec<_>>())
    }
}

impl<'a> IntoIterator for &'a TypeList {
    type Item = &'a Type;
    type IntoIter = slice::Iter<'a, Type>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for TypeList {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.as_slice().serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for TypeList {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::<Type>::deserialize(deserializer).map(Self::from)
    }
}

struct TypePlaceholder(&'static str);

impl fmt::Debug for TypePlaceholder {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl fmt::Debug for Type {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Type::Nominal {
                id,
                params,
                writable,
            } => {
                let mut s = f.debug_struct("Nominal");
                s.field("id", id).field("params", params);
                if *writable {
                    s.field("writable", writable);
                }
                s.finish()
            }
            Type::Function(f_ty) => {
                let mut s = f.debug_struct("Function");
                s.field("params", &f_ty.params)
                    .field("bounds", &f_ty.bounds)
                    .field("return_type", &f_ty.return_type)
                    .finish()
            }
            Type::Var { id, hint } => {
                let mut s = f.debug_struct("Var");
                s.field("id", id);
                if let Some(h) = hint {
                    s.field("hint", h);
                }
                s.finish()
            }
            Type::Uninferred => f
                .debug_struct("Var")
                .field("id", &TypePlaceholder("uninferred"))
                .finish(),
            Type::Ignored => f
                .debug_struct("Var")
                .field("id", &TypePlaceholder("ignored"))
                .finish(),
            Type::Forall { vars, body } => f
                .debug_struct("Forall")
                .field("vars", vars)
                .field("body", body)
                .finish(),
            Type::Parameter(name) => f.debug_tuple("Parameter").field(name).finish(),
            Type::Never => write!(f, "Never"),
            Type::Tuple(elements) => f.debug_tuple("Tuple").field(elements).finish(),
            Type::Array { length, element } => f
                .debug_struct("Array")
                .field("length", length)
                .field("element", element)
                .finish(),
            Type::Error(_) => write!(f, "Error"),
            Type::ImportNamespace(package_id) => {
                f.debug_tuple("ImportNamespace").field(package_id).finish()
            }
            Type::ReceiverPlaceholder => write!(f, "ReceiverPlaceholder"),
            Type::Simple(kind) => f.debug_tuple("Simple").field(kind).finish(),
            Type::Compound {
                kind,
                args,
                writable,
            } => {
                let mut s = f.debug_struct("Compound");
                s.field("kind", kind).field("args", args);
                if *writable {
                    s.field("writable", writable);
                }
                s.finish()
            }
        }
    }
}

impl PartialEq for Type {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Type::Nominal {
                    id: id1,
                    params: params1,
                    writable: w1,
                },
                Type::Nominal {
                    id: id2,
                    params: params2,
                    writable: w2,
                },
            ) => id1 == id2 && params1 == params2 && w1 == w2,
            (Type::Function(f1), Type::Function(f2)) => f1 == f2,
            (Type::Var { id: id1, .. }, Type::Var { id: id2, .. }) => id1 == id2,
            (Type::Uninferred, Type::Uninferred)
            | (Type::Ignored, Type::Ignored)
            | (Type::Error(_), Type::Error(_)) => true,
            (
                Type::Forall {
                    vars: vars1,
                    body: body1,
                },
                Type::Forall {
                    vars: vars2,
                    body: body2,
                },
            ) => vars1 == vars2 && body1 == body2,
            (Type::Parameter(name1), Type::Parameter(name2)) => name1 == name2,
            (Type::Never, Type::Never) => true,
            (Type::Tuple(elems1), Type::Tuple(elems2)) => elems1 == elems2,
            (
                Type::Array {
                    length: length1,
                    element: element1,
                },
                Type::Array {
                    length: length2,
                    element: element2,
                },
            ) => length1 == length2 && element1 == element2,
            (Type::ImportNamespace(m1), Type::ImportNamespace(m2)) => m1 == m2,
            (Type::ReceiverPlaceholder, Type::ReceiverPlaceholder) => true,
            (Type::Simple(k1), Type::Simple(k2)) => k1 == k2,
            (
                Type::Compound {
                    kind: k1,
                    args: a1,
                    writable: w1,
                },
                Type::Compound {
                    kind: k2,
                    args: a2,
                    writable: w2,
                },
            ) => k1 == k2 && a1 == a2 && w1 == w2,
            _ => false,
        }
    }
}

impl Eq for Type {}

impl Hash for Type {
    fn hash<H: Hasher>(&self, state: &mut H) {
        mem::discriminant(self).hash(state);
        match self {
            Type::Simple(kind) => kind.hash(state),
            Type::Compound {
                kind,
                args,
                writable,
            } => {
                kind.hash(state);
                args.hash(state);
                writable.hash(state);
            }
            Type::Nominal {
                id,
                params,
                writable,
            } => {
                id.hash(state);
                params.hash(state);
                writable.hash(state);
            }
            Type::ImportNamespace(package_id) => package_id.hash(state),
            Type::Function(function) => {
                function.params.len().hash(state);
                for parameter in &function.params {
                    parameter.ty.hash(state);
                }
                function.bounds.len().hash(state);
                for bound in &function.bounds {
                    bound.param_name.hash(state);
                    bound.generic.hash(state);
                    bound.ty.hash(state);
                }
                function.return_type.hash(state);
            }
            Type::Var { id, .. } => id.hash(state),
            Type::Forall { vars, body } => {
                vars.hash(state);
                body.hash(state);
            }
            Type::Parameter(name) => name.hash(state),
            Type::Tuple(elements) => elements.hash(state),
            Type::Array { length, element } => {
                length.hash(state);
                element.hash(state);
            }
            Type::Uninferred
            | Type::Ignored
            | Type::Never
            | Type::Error(_)
            | Type::ReceiverPlaceholder => {}
        }
    }
}

impl Type {
    fn simple(kind: SimpleKind) -> Type {
        Self::Simple(kind)
    }

    pub fn compound(kind: CompoundKind, args: Vec<Type>) -> Type {
        Self::qualified_compound(kind, args, false)
    }

    pub fn qualified_compound(kind: CompoundKind, args: Vec<Type>, writable: bool) -> Type {
        debug_assert!(
            !writable || kind.accepts_write_qualifier(),
            "writable flag is restricted to Slice, Map, Ref, and VarArgs"
        );
        let args = if kind.carries_write_permission()
            && !writable
            && args.iter().any(Type::demotion_changes)
        {
            args.iter().map(Type::demoted).collect()
        } else {
            args
        };
        Self::Compound {
            kind,
            args: args.into(),
            writable,
        }
    }

    /// Whether a write permission appears anywhere in this type.
    pub fn contains_write_permission(&self) -> bool {
        match self {
            Type::Compound { args, writable, .. } => {
                *writable || args.iter().any(Type::contains_write_permission)
            }
            Type::Nominal {
                params, writable, ..
            } => *writable || params.iter().any(Type::contains_write_permission),
            Type::Tuple(elements) => elements.iter().any(Type::contains_write_permission),
            Type::Array { element, .. } => element.contains_write_permission(),
            _ => false,
        }
    }

    /// Whether a type parameter appears anywhere in this type.
    pub fn contains_type_parameter(&self) -> bool {
        matches!(self, Type::Parameter(_))
            || self
                .children()
                .into_iter()
                .any(Type::contains_type_parameter)
    }

    pub fn is_writable(&self) -> bool {
        matches!(
            self,
            Type::Compound { writable: true, .. } | Type::Nominal { writable: true, .. }
        )
    }

    pub fn make_writable(self) -> Type {
        match self {
            Type::Compound { kind, args, .. } if kind.accepts_write_qualifier() => {
                Type::qualified_compound(kind, args.to_vec(), true)
            }
            Type::Nominal { id, params, .. } => Type::Nominal {
                id,
                params,
                writable: true,
            },
            other => other,
        }
    }

    /// A deep clone's type: fresh writable storage at every built-in
    /// container layer, nominal elements copied shallowly.
    pub fn writable_clone_result(&self) -> Type {
        match self {
            Type::Compound { kind, args, .. }
                if matches!(kind, CompoundKind::Slice | CompoundKind::EnumeratedSlice) =>
            {
                let [element] = args.as_slice() else {
                    return self.clone();
                };
                Type::qualified_compound(*kind, vec![element.writable_clone_result()], true)
            }
            Type::Compound {
                kind: CompoundKind::Map,
                args,
                ..
            } => {
                let [key, value] = args.as_slice() else {
                    return self.clone();
                };
                Type::qualified_compound(
                    CompoundKind::Map,
                    vec![key.clone(), value.writable_clone_result()],
                    true,
                )
            }
            Type::Tuple(elements) => {
                Type::Tuple(elements.iter().map(Type::writable_clone_result).collect())
            }
            other => other.clone(),
        }
    }

    /// This type with its own write permission removed, type arguments untouched.
    pub fn shallow_demoted(&self) -> Type {
        match self {
            Type::Compound {
                kind,
                args,
                writable: _,
            } => Type::Compound {
                kind: *kind,
                args: args.clone(),
                writable: false,
            },
            Type::Nominal {
                id,
                params,
                writable: _,
            } => Type::Nominal {
                id: id.clone(),
                params: params.clone(),
                writable: false,
            },
            other => other.clone(),
        }
    }

    /// Whether `demoted` would return a different type. Must mirror `demoted`.
    pub fn demotion_changes(&self) -> bool {
        match self {
            Type::Compound { args, writable, .. } => {
                *writable || args.iter().any(Type::demotion_changes)
            }
            Type::Nominal {
                params, writable, ..
            } => *writable || params.iter().any(Type::demotion_changes),
            Type::Tuple(elements) => elements.iter().any(Type::demotion_changes),
            Type::Array { element, .. } => element.demotion_changes(),
            Type::Function(f) => f.return_type.demotion_changes(),
            Type::Forall { body, .. } => body.demotion_changes(),
            _ => false,
        }
    }

    pub fn demoted(&self) -> Type {
        match self {
            Type::Compound {
                kind,
                args,
                writable: _,
            } => Type::Compound {
                kind: *kind,
                args: args.iter().map(Type::demoted).collect(),
                writable: false,
            },
            Type::Nominal {
                id,
                params,
                writable: _,
            } => Type::Nominal {
                id: id.clone(),
                params: params.iter().map(Type::demoted).collect(),
                writable: false,
            },
            Type::Tuple(elements) => Type::Tuple(elements.iter().map(Type::demoted).collect()),
            Type::Array { length, element } => Type::Array {
                length: *length,
                element: Box::new(element.demoted()),
            },
            // A read-only owner hands out a function whose result is read-only.
            // Parameters are contravariant, so they keep their permission.
            Type::Function(f) => f.rebuild(
                f.params.clone(),
                f.bounds.clone(),
                Box::new(f.return_type.demoted()),
            ),
            Type::Forall { vars, body } => Type::Forall {
                vars: vars.clone(),
                body: Box::new(body.demoted()),
            },
            _ => self.clone(),
        }
    }

    pub fn function(
        params: Vec<FunctionParameter>,
        bounds: Vec<Bound>,
        return_type: Box<Type>,
    ) -> Type {
        Type::Function(Arc::new(FunctionType {
            params,
            bounds,
            return_type,
        }))
    }

    pub fn int() -> Type {
        Self::simple(SimpleKind::Int)
    }

    pub fn string() -> Type {
        Self::simple(SimpleKind::String)
    }

    pub fn bool() -> Type {
        Self::simple(SimpleKind::Bool)
    }

    pub fn unit() -> Type {
        Self::simple(SimpleKind::Unit)
    }

    pub fn test_context() -> Type {
        Type::Nominal {
            id: Symbol::from_raw(TEST_CONTEXT_ID),
            params: TypeList::new(),
            writable: false,
        }
    }

    pub fn is_test_context(&self) -> bool {
        self.strip_refs().get_qualified_id() == Some(TEST_CONTEXT_ID)
    }
}

pub const TEST_CONTEXT_ID: &str = "**test_prelude.TestContext";

#[derive(Clone, Copy)]
pub enum ScaledImaginary {
    FloatLeft(f64),
    FloatRight(f64),
}

pub fn scaled_imaginary(
    left_coefficient: Option<f64>,
    left_is_float: bool,
    right_coefficient: Option<f64>,
    right_is_float: bool,
) -> Option<ScaledImaginary> {
    if let Some(coefficient) = right_coefficient
        && left_is_float
    {
        Some(ScaledImaginary::FloatLeft(coefficient))
    } else if let Some(coefficient) = left_coefficient
        && right_is_float
    {
        Some(ScaledImaginary::FloatRight(coefficient))
    } else {
        None
    }
}

impl Type {
    pub fn uninferred() -> Self {
        Self::Uninferred
    }

    pub fn is_uninferred(&self) -> bool {
        matches!(self, Self::Uninferred)
    }

    pub fn ignored() -> Self {
        Self::Ignored
    }

    pub fn get_type_params(&self) -> Option<&[Type]> {
        match self {
            Type::Nominal { params, .. } => Some(params),
            Type::Compound { args, .. } => Some(args),
            _ => None,
        }
    }

    pub fn without_permissions(&self) -> Type {
        self.map_children(Type::without_permissions)
            .shallow_demoted()
    }

    pub fn map_children(&self, mut map: impl FnMut(&Type) -> Type) -> Type {
        match self {
            Self::Nominal {
                id,
                params: parameters,
                writable,
            } => Self::Nominal {
                id: id.clone(),
                params: parameters.iter().map(&mut map).collect(),
                writable: *writable,
            },
            Self::Compound {
                kind,
                args: arguments,
                writable,
            } => Self::Compound {
                kind: *kind,
                args: arguments.iter().map(&mut map).collect(),
                writable: *writable,
            },
            Self::Function(function) => {
                let parameters = function
                    .params
                    .iter()
                    .map(|parameter| parameter.with_type(map(&parameter.ty)))
                    .collect();
                let bounds = function
                    .bounds
                    .iter()
                    .map(|bound| Bound {
                        param_name: bound.param_name.clone(),
                        generic: map(&bound.generic),
                        ty: map(&bound.ty),
                    })
                    .collect();
                function.rebuild(parameters, bounds, Box::new(map(&function.return_type)))
            }
            Self::Tuple(elements) => Self::Tuple(elements.iter().map(&mut map).collect()),
            Self::Array { element, length } => Self::Array {
                element: Box::new(map(element)),
                length: *length,
            },
            Self::Forall { vars, body } => Self::Forall {
                vars: vars.clone(),
                body: Box::new(map(body)),
            },
            Self::Simple(_)
            | Self::ImportNamespace(_)
            | Self::Var { .. }
            | Self::Uninferred
            | Self::Ignored
            | Self::Parameter(_)
            | Self::Never
            | Self::Error(_)
            | Self::ReceiverPlaceholder => self.clone(),
        }
    }

    /// Direct child types, for read-only walks. Excludes `Function.bounds`.
    pub fn children(&self) -> TypeChildren<'_> {
        match self {
            Type::Nominal { params, .. } => TypeChildren::Types(params.iter()),
            Type::Compound { args, .. } => TypeChildren::Types(args.iter()),
            Type::Function(f) => {
                TypeChildren::Function(f.params.iter(), Some(f.return_type.as_ref()))
            }
            Type::Tuple(elements) => TypeChildren::Types(elements.iter()),
            Type::Array { element, .. } => TypeChildren::One(Some(element)),
            Type::Forall { body, .. } => TypeChildren::One(Some(body)),
            _ => TypeChildren::One(None),
        }
    }
}

#[derive(Clone)]
pub enum TypeChildren<'a> {
    Types(slice::Iter<'a, Type>),
    Function(slice::Iter<'a, FunctionParameter>, Option<&'a Type>),
    One(Option<&'a Type>),
}

impl<'a> Iterator for TypeChildren<'a> {
    type Item = &'a Type;

    fn next(&mut self) -> Option<&'a Type> {
        match self {
            TypeChildren::Types(types) => types.next(),
            TypeChildren::Function(params, return_type) => params
                .next()
                .map(|param| &param.ty)
                .or_else(|| return_type.take()),
            TypeChildren::One(child) => child.take(),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.len();
        (len, Some(len))
    }
}

impl ExactSizeIterator for TypeChildren<'_> {
    fn len(&self) -> usize {
        match self {
            TypeChildren::Types(types) => types.len(),
            TypeChildren::Function(params, return_type) => {
                params.len() + usize::from(return_type.is_some())
            }
            TypeChildren::One(child) => usize::from(child.is_some()),
        }
    }
}

impl DoubleEndedIterator for TypeChildren<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        match self {
            TypeChildren::Types(types) => types.next_back(),
            TypeChildren::Function(params, return_type) => return_type
                .take()
                .or_else(|| params.next_back().map(|param| &param.ty)),
            TypeChildren::One(child) => child.take(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumericFamily {
    SignedInt,
    UnsignedInt,
    Float,
    Complex,
}

impl NumericFamily {
    pub fn is_integer(self) -> bool {
        matches!(self, Self::SignedInt | Self::UnsignedInt)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum CompoundKind {
    Ref,
    Slice,
    EnumeratedSlice,
    Map,
    Channel,
    Sender,
    Receiver,
    VarArgs,
}

impl CompoundKind {
    pub fn carries_write_permission(self) -> bool {
        matches!(
            self,
            CompoundKind::Slice
                | CompoundKind::EnumeratedSlice
                | CompoundKind::Map
                | CompoundKind::Ref
        )
    }

    /// Whether `mut` may qualify this kind. A `VarArgs` accepts it for the
    /// storage a spread hands over, without being a hop that gates elements.
    pub fn accepts_write_qualifier(self) -> bool {
        self.carries_write_permission() || matches!(self, CompoundKind::VarArgs)
    }

    pub fn leaf_name(self) -> &'static str {
        match self {
            CompoundKind::Ref => "Ref",
            CompoundKind::Slice => "Slice",
            CompoundKind::EnumeratedSlice => "EnumeratedSlice",
            CompoundKind::Map => "Map",
            CompoundKind::Channel => "Channel",
            CompoundKind::Sender => "Sender",
            CompoundKind::Receiver => "Receiver",
            CompoundKind::VarArgs => "VarArgs",
        }
    }

    pub fn from_name(name: &str) -> Option<CompoundKind> {
        Some(match name {
            "Ref" => CompoundKind::Ref,
            "Slice" => CompoundKind::Slice,
            "EnumeratedSlice" => CompoundKind::EnumeratedSlice,
            "Map" => CompoundKind::Map,
            "Channel" => CompoundKind::Channel,
            "Sender" => CompoundKind::Sender,
            "Receiver" => CompoundKind::Receiver,
            "VarArgs" => CompoundKind::VarArgs,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SimpleKind {
    Int,
    Int8,
    Int16,
    Int32,
    Int64,
    Uint,
    Uint8,
    Uint16,
    Uint32,
    Uint64,
    Uintptr,
    Byte,
    Float32,
    Float64,
    Complex64,
    Complex128,
    Rune,
    Bool,
    String,
    Unit,
}

impl SimpleKind {
    pub fn leaf_name(self) -> &'static str {
        match self {
            SimpleKind::Int => "int",
            SimpleKind::Int8 => "int8",
            SimpleKind::Int16 => "int16",
            SimpleKind::Int32 => "int32",
            SimpleKind::Int64 => "int64",
            SimpleKind::Uint => "uint",
            SimpleKind::Uint8 => "uint8",
            SimpleKind::Uint16 => "uint16",
            SimpleKind::Uint32 => "uint32",
            SimpleKind::Uint64 => "uint64",
            SimpleKind::Uintptr => "uintptr",
            SimpleKind::Byte => "byte",
            SimpleKind::Float32 => "float32",
            SimpleKind::Float64 => "float64",
            SimpleKind::Complex64 => "complex64",
            SimpleKind::Complex128 => "complex128",
            SimpleKind::Rune => "rune",
            SimpleKind::Bool => "bool",
            SimpleKind::String => "string",
            SimpleKind::Unit => "Unit",
        }
    }

    pub fn from_name(name: &str) -> Option<SimpleKind> {
        Some(match name {
            "int" => SimpleKind::Int,
            "int8" => SimpleKind::Int8,
            "int16" => SimpleKind::Int16,
            "int32" => SimpleKind::Int32,
            "int64" => SimpleKind::Int64,
            "uint" => SimpleKind::Uint,
            "uint8" => SimpleKind::Uint8,
            "uint16" => SimpleKind::Uint16,
            "uint32" => SimpleKind::Uint32,
            "uint64" => SimpleKind::Uint64,
            "uintptr" => SimpleKind::Uintptr,
            "byte" => SimpleKind::Byte,
            "float32" => SimpleKind::Float32,
            "float64" => SimpleKind::Float64,
            "complex64" => SimpleKind::Complex64,
            "complex128" => SimpleKind::Complex128,
            "rune" => SimpleKind::Rune,
            "bool" => SimpleKind::Bool,
            "string" => SimpleKind::String,
            "Unit" => SimpleKind::Unit,
            _ => return None,
        })
    }

    pub fn is_arithmetic(self) -> bool {
        !matches!(
            self,
            SimpleKind::Bool | SimpleKind::String | SimpleKind::Unit
        )
    }

    pub fn is_ordered(self) -> bool {
        self.is_arithmetic() && !matches!(self, SimpleKind::Complex64 | SimpleKind::Complex128)
    }

    pub fn integer_range(self) -> Option<(i128, i128)> {
        use SimpleKind::*;
        Some(match self {
            Int8 => (i8::MIN as i128, i8::MAX as i128),
            Int16 => (i16::MIN as i128, i16::MAX as i128),
            Int32 | Rune => (i32::MIN as i128, i32::MAX as i128),
            Int | Int64 => (i64::MIN as i128, i64::MAX as i128),
            Uint8 | Byte => (0, u8::MAX as i128),
            Uint16 => (0, u16::MAX as i128),
            Uint32 => (0, u32::MAX as i128),
            Uint | Uint64 | Uintptr => (0, u64::MAX as i128),
            _ => return None,
        })
    }

    /// The bits that a value of this numeric kind takes, with `int` and `uint` taking 64 as on 64-bit targets.
    pub fn numeric_bits(self) -> Option<u32> {
        use SimpleKind::*;
        Some(match self {
            Int8 | Uint8 | Byte => 8,
            Int16 | Uint16 => 16,
            Int32 | Rune | Uint32 | Float32 => 32,
            Int | Int64 | Uint | Uint64 | Uintptr | Float64 | Complex64 => 64,
            Complex128 => 128,
            Bool | String | Unit => return None,
        })
    }

    pub fn is_integer(self) -> bool {
        self.is_signed_int() || self.is_unsigned_int()
    }

    pub fn is_unsigned_int(self) -> bool {
        matches!(
            self,
            SimpleKind::Byte
                | SimpleKind::Uint
                | SimpleKind::Uint8
                | SimpleKind::Uint16
                | SimpleKind::Uint32
                | SimpleKind::Uint64
        )
    }

    pub fn is_unsigned(self) -> bool {
        self.is_unsigned_int() || self == SimpleKind::Uintptr
    }

    pub fn sized_name(self) -> &'static str {
        match self {
            SimpleKind::Int | SimpleKind::Int64 => "int64",
            SimpleKind::Uint | SimpleKind::Uint64 | SimpleKind::Uintptr => "uint64",
            SimpleKind::Byte | SimpleKind::Uint8 => "uint8",
            kind => kind.leaf_name(),
        }
    }

    pub fn is_signed_int(self) -> bool {
        matches!(
            self,
            SimpleKind::Int
                | SimpleKind::Int8
                | SimpleKind::Int16
                | SimpleKind::Int32
                | SimpleKind::Int64
                | SimpleKind::Rune
        )
    }

    pub fn is_float(self) -> bool {
        matches!(self, SimpleKind::Float32 | SimpleKind::Float64)
    }

    fn is_complex(self) -> bool {
        matches!(self, SimpleKind::Complex64 | SimpleKind::Complex128)
    }

    fn numeric_family(self) -> Option<NumericFamily> {
        if self.is_signed_int() {
            Some(NumericFamily::SignedInt)
        } else if self.is_unsigned() {
            Some(NumericFamily::UnsignedInt)
        } else if self.is_float() {
            Some(NumericFamily::Float)
        } else if self.is_complex() {
            Some(NumericFamily::Complex)
        } else {
            None
        }
    }
}

impl Type {
    pub fn get_function_ret(&self) -> Option<&Type> {
        match self {
            Type::Function(f) => Some(&f.return_type),
            _ => None,
        }
    }

    pub fn is_stringer_signature(&self, peel: impl Fn(&Type) -> Type) -> bool {
        let func = match self {
            Type::Forall { body, .. } => body.as_ref(),
            other => other,
        };
        matches!(
            func,
            Type::Function(f)
                if f.params.len() == 1
                    && matches!(peel(&f.return_type), Type::Simple(SimpleKind::String))
        )
    }

    pub fn is_equals_signature(&self, peel: impl Fn(&Type) -> Type) -> bool {
        let func = match self {
            Type::Forall { body, .. } => body.as_ref(),
            other => other,
        };
        matches!(
            func,
            Type::Function(f)
                if f.params.len() == 2
                    && matches!(peel(&f.return_type), Type::Simple(SimpleKind::Bool))
                    && peel(&f.params[0].ty) == peel(&f.params[1].ty)
                    && !peel(&f.params[0].ty).is_ref()
        )
    }

    pub fn is_equals_bound_signature(
        &self,
        param_name: &str,
        peel: impl Fn(&Type) -> Type,
    ) -> bool {
        let func = match self {
            Type::Forall { body, .. } => body.as_ref(),
            other => other,
        };
        matches!(
            func,
            Type::Function(f)
                if f.params.len() == 1
                    && peel(&f.return_type).is_boolean()
                    && matches!(&f.params[0].ty, Type::Parameter(name) if name.as_str() == param_name)
        )
    }

    pub fn equals_receiver_vars(
        &self,
        owner_id: &str,
        arity: usize,
        peel: impl Fn(&Type) -> Type,
    ) -> Option<Vec<EcoString>> {
        if !self.is_equals_signature(&peel) {
            return None;
        }
        let (quantified, func): (&[EcoString], &Type) = match self {
            Type::Forall { vars, body } => (vars, body.as_ref()),
            other => (&[], other),
        };
        if quantified.len() != arity {
            return None;
        }
        let Type::Function(f) = func else {
            return None;
        };
        let Type::Nominal { id, params, .. } = peel(&f.params[0].ty) else {
            return None;
        };
        if id.as_str() != owner_id || params.len() != arity {
            return None;
        }
        let mut vars = Vec::with_capacity(arity);
        for param in params.iter().cloned() {
            let Type::Parameter(name) = param else {
                return None;
            };
            if vars.contains(&name) {
                return None;
            }
            vars.push(name);
        }
        if !quantified.iter().all(|v| vars.contains(v)) {
            return None;
        }
        Some(vars)
    }

    pub fn has_name(&self, name: &str) -> bool {
        match self {
            Type::Nominal { id, .. } => id.last_segment() == name,
            Type::Simple(kind) => kind.leaf_name() == name,
            Type::Compound { kind, .. } => kind.leaf_name() == name,
            _ => false,
        }
    }

    pub fn get_qualified_id(&self) -> Option<&str> {
        self.nominal_id().map(Symbol::as_str)
    }

    pub fn nominal_id(&self) -> Option<&Symbol> {
        match self {
            Type::Nominal { id, .. } => Some(id),
            _ => None,
        }
    }

    pub fn is_result(&self) -> bool {
        self.has_qualified_id("prelude.Result")
    }

    pub fn is_option(&self) -> bool {
        self.has_qualified_id("prelude.Option")
    }

    pub fn is_partial(&self) -> bool {
        self.has_qualified_id("prelude.Partial")
    }

    pub fn is_value_and_bool(&self) -> bool {
        matches!(self, Type::Tuple(elements) if elements.len() == 2 && elements[1].is_boolean())
    }

    pub fn option_of(inner: Type) -> Type {
        Type::Nominal {
            id: Symbol::from_parts(PRELUDE_PACKAGE_ID, "Option"),
            params: vec![inner].into(),
            writable: false,
        }
    }

    fn has_qualified_id(&self, qualified_id: &str) -> bool {
        matches!(self, Type::Nominal { id, .. } if id.as_str() == qualified_id)
    }

    pub fn is_unit(&self) -> bool {
        self.is_simple(SimpleKind::Unit)
    }

    pub fn tuple_arity(&self) -> Option<usize> {
        match self {
            Type::Tuple(elements) => Some(elements.len()),
            _ => None,
        }
    }

    pub fn is_tuple(&self) -> bool {
        matches!(self, Type::Tuple(_))
    }

    pub fn array_len(&self) -> Option<u64> {
        match self {
            Type::Array { length, .. } => Some(*length),
            _ => None,
        }
    }

    pub fn as_import_namespace(&self) -> Option<&str> {
        match self {
            Type::ImportNamespace(package_id) => Some(package_id),
            _ => None,
        }
    }

    pub fn as_compound(&self) -> Option<(CompoundKind, &[Type])> {
        match self {
            Type::Compound { kind, args, .. } => Some((*kind, args.as_slice())),
            _ => None,
        }
    }

    pub fn is_native(&self, kind: CompoundKind) -> bool {
        self.as_compound().is_some_and(|(k, _)| k == kind)
    }

    pub fn is_ref(&self) -> bool {
        self.is_native(CompoundKind::Ref)
    }

    pub fn is_slice(&self) -> bool {
        self.is_native(CompoundKind::Slice)
    }

    pub fn is_map(&self) -> bool {
        self.is_native(CompoundKind::Map)
    }

    pub fn is_channel(&self) -> bool {
        self.is_native(CompoundKind::Channel)
    }

    pub fn is_receiver_placeholder(&self) -> bool {
        matches!(self, Type::ReceiverPlaceholder)
    }

    pub fn is_unknown(&self) -> bool {
        self.has_qualified_id("prelude.Unknown")
    }

    pub fn is_receiver(&self) -> bool {
        self.is_native(CompoundKind::Receiver)
    }

    pub fn is_ignored(&self) -> bool {
        matches!(self, Type::Ignored)
    }

    pub fn is_placeholder(&self) -> bool {
        matches!(self, Type::Uninferred | Type::Ignored)
    }

    pub fn is_variadic(&self) -> Option<Type> {
        let last = self.get_function_params()?.last()?;
        match last.ty.as_compound()? {
            (CompoundKind::VarArgs, _) => last.ty.inner(),
            _ => None,
        }
    }

    pub fn is_string(&self) -> bool {
        self.is_simple(SimpleKind::String)
    }

    fn is_slice_of_simple(&self, element: SimpleKind) -> bool {
        match self.as_compound() {
            Some((CompoundKind::Slice, [elem])) => elem.is_simple(element),
            _ => false,
        }
    }

    pub fn is_byte_slice(&self) -> bool {
        self.is_slice_of_simple(SimpleKind::Byte) || self.is_slice_of_simple(SimpleKind::Uint8)
    }

    pub fn as_simple(&self) -> Option<SimpleKind> {
        match self {
            Type::Simple(kind) => Some(*kind),
            _ => None,
        }
    }

    pub fn is_simple(&self, kind: SimpleKind) -> bool {
        self.as_simple() == Some(kind)
    }

    pub fn is_boolean(&self) -> bool {
        self.is_simple(SimpleKind::Bool)
    }

    pub fn is_rune(&self) -> bool {
        self.is_simple(SimpleKind::Rune)
    }

    pub fn is_float(&self) -> bool {
        self.as_simple().is_some_and(SimpleKind::is_float)
    }

    pub fn is_variable(&self) -> bool {
        matches!(self, Type::Var { .. })
    }

    /// A transparent alias over this keeps its name, wrapped in a `Nominal`
    /// that unification peels back to it.
    pub fn is_structural_alias_body(&self) -> bool {
        matches!(
            self,
            Type::Simple(_) | Type::Compound { .. } | Type::Array { .. } | Type::Tuple(_)
        )
    }

    pub fn is_numeric(&self) -> bool {
        self.as_simple().is_some_and(SimpleKind::is_arithmetic)
    }

    pub fn is_complex(&self) -> bool {
        self.as_simple().is_some_and(SimpleKind::is_complex)
    }

    pub fn is_unsigned_int(&self) -> bool {
        self.as_simple().is_some_and(SimpleKind::is_unsigned_int)
    }

    pub fn is_never(&self) -> bool {
        matches!(self, Type::Never)
    }

    pub fn is_error(&self) -> bool {
        matches!(self, Type::Error(_))
    }

    pub fn contains_error(&self) -> bool {
        self.reported_error().is_some()
    }

    pub fn reported_error(&self) -> Option<ErrorReported> {
        match self {
            Type::Error(reported) => Some(*reported),
            _ => self.children().into_iter().find_map(Type::reported_error),
        }
    }

    pub fn has_variables(&self) -> bool {
        self.is_variable() || self.children().into_iter().any(Type::has_variables)
    }

    pub fn collect_variables(&self, out: &mut Vec<TypeVarId>) {
        if let Type::Var { id, .. } = self {
            out.push(*id);
        }
        for child in self.children() {
            child.collect_variables(out);
        }
    }

    pub fn has_unbound_variables(&self) -> bool {
        match self {
            Type::Var { hint, .. } => hint.is_some(),
            _ => self.children().into_iter().any(Type::has_unbound_variables),
        }
    }

    pub fn collect_unbound_variables(&self, out: &mut Vec<TypeVarId>) {
        if let Type::Var { id, hint: Some(_) } = self {
            out.push(*id);
        }
        for child in self.children() {
            child.collect_unbound_variables(out);
        }
    }

    pub fn remove_found_type_names(&self, names: &mut FxHashSet<EcoString>) {
        if names.is_empty() {
            return;
        }

        match self {
            Type::Nominal { id, params, .. } => {
                names.remove(id.last_segment());
                for param in params {
                    param.remove_found_type_names(names);
                }
            }
            Type::Function(f) => {
                for param in &f.params {
                    param.ty.remove_found_type_names(names);
                }
                f.return_type.remove_found_type_names(names);
                for bound in &f.bounds {
                    bound.generic.remove_found_type_names(names);
                    bound.ty.remove_found_type_names(names);
                }
            }
            Type::Forall { body, .. } => {
                body.remove_found_type_names(names);
            }
            Type::Var { .. } => {}
            Type::Parameter(name) => {
                names.remove(name);
            }
            Type::Tuple(elements) => {
                for element in elements {
                    element.remove_found_type_names(names);
                }
            }
            Type::Compound { kind, args, .. } => {
                names.remove(kind.leaf_name());
                for arg in args {
                    arg.remove_found_type_names(names);
                }
            }
            Type::Array { element, .. } => {
                names.remove("Array");
                element.remove_found_type_names(names);
            }
            Type::Simple(kind) => {
                names.remove(kind.leaf_name());
            }
            Type::Never
            | Type::Uninferred
            | Type::Ignored
            | Type::Error(_)
            | Type::ImportNamespace(_)
            | Type::ReceiverPlaceholder => {}
        }
    }
}

impl Type {
    pub fn display_name(&self) -> Option<DisplayName<'_>> {
        match self {
            Type::Simple(kind) => Some(DisplayName(kind.leaf_name())),
            Type::Compound { kind, args, .. } => match kind {
                CompoundKind::Ref => args.first().and_then(|inner| inner.display_name()),
                _ => Some(DisplayName(kind.leaf_name())),
            },
            Type::Nominal { id, .. } => Some(DisplayName(id.last_segment())),
            Type::ImportNamespace(_) => self.namespace_name().map(DisplayName),
            Type::Array { .. } => Some(DisplayName("Array")),
            _ => None,
        }
    }

    pub fn namespace_name(&self) -> Option<&str> {
        let Type::ImportNamespace(package_id) = self else {
            return None;
        };
        let path = strip_go_prefix(package_id).unwrap_or(package_id);
        path.rsplit('/').next()
    }

    pub fn wraps(&self, is_wrapper: impl Fn(&Type) -> bool, inner: &Type) -> bool {
        is_wrapper(self)
            && self
                .get_type_params()
                .and_then(|p| p.first())
                .is_some_and(|first| *first == *inner)
    }

    pub fn get_function_params(&self) -> Option<&[FunctionParameter]> {
        match self {
            Type::Function(f) => Some(&f.params),
            _ => None,
        }
    }

    pub fn param_count(&self) -> usize {
        match self {
            Type::Function(f) => f.params.len(),
            _ => 0,
        }
    }

    pub fn with_replaced_first_param(&self, new_first: &Type) -> Type {
        match self {
            Type::Function(f) => {
                if f.params.is_empty() {
                    return self.clone();
                }
                let mut new_params = f.params.clone();
                new_params[0] = new_params[0].with_type(new_first.clone());
                f.rebuild(new_params, f.bounds.clone(), f.return_type.clone())
            }
            Type::Forall { vars, body } => Type::Forall {
                vars: vars.clone(),
                body: Box::new(body.with_replaced_first_param(new_first)),
            },
            _ => self.clone(),
        }
    }

    pub fn get_bounds(&self) -> &[Bound] {
        match self {
            Type::Function(f) => &f.bounds,
            Type::Forall { body, .. } => body.get_bounds(),
            _ => &[],
        }
    }

    pub fn get_qualified_name(&self) -> Option<Symbol> {
        let mut current = self;
        while current.is_ref() {
            current = current.get_type_params()?.first()?;
        }
        match current {
            Type::Nominal { id, .. } => Some(id.clone()),
            Type::Simple(kind) => Some(Symbol::from_parts(PRELUDE_PACKAGE_ID, kind.leaf_name())),
            Type::Compound { kind, .. } => {
                Some(Symbol::from_parts(PRELUDE_PACKAGE_ID, kind.leaf_name()))
            }
            _ => None,
        }
    }

    pub fn inner(&self) -> Option<Type> {
        self.get_type_params()
            .and_then(|args| args.first().cloned())
    }

    pub fn ok_type(&self) -> Type {
        debug_assert!(
            self.is_result() || self.is_option() || self.is_partial(),
            "ok_type called on non-Result/Option/Partial type"
        );
        self.inner()
            .expect("Result/Option/Partial should have inner type")
    }

    pub fn err_type(&self) -> Type {
        debug_assert!(
            self.is_result() || self.is_partial(),
            "err_type called on non-Result/Partial type"
        );
        self.get_type_params()
            .and_then(|args| args.get(1).cloned())
            .expect("Result/Partial should have error type")
    }
}

/// Resolve transparent aliases from their canonical definition targets. The
/// cycle guard defends against invalid external definitions and recovery types.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IterSeqKind {
    Seq,
    Seq2,
}

pub fn peel_to_iter_seq<'d, F>(ty: &Type, lookup: F) -> Option<(IterSeqKind, Type)>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let mut current = ty.clone();
    let mut seen: Vec<Symbol> = Vec::new();
    loop {
        let Type::Nominal {
            id,
            params,
            writable,
        } = &current
        else {
            return None;
        };
        match id.as_str() {
            "go:iter.Seq" => return Some((IterSeqKind::Seq, current)),
            "go:iter.Seq2" => return Some((IterSeqKind::Seq2, current)),
            _ => {}
        }
        if seen.contains(id) {
            return None;
        }
        seen.push(id.clone());
        let next = lookup(id.as_str())?.instantiate_alias_target(params, *writable)?;
        current = next.unwrap_forall().strip_refs();
    }
}

pub fn unalias<'d, F>(ty: &Type, lookup: F) -> Type
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let mut current = ty.unwrap_forall().clone();
    let mut seen: FxHashSet<Type> = FxHashSet::default();
    while let Type::Nominal {
        id,
        params,
        writable,
    } = &current
    {
        let writable = *writable;
        let Some(target) = lookup(id.as_str())
            .and_then(|definition| definition.instantiate_alias_target(params, writable))
        else {
            break;
        };
        if !seen.insert(current.clone()) {
            break;
        }
        current = target.unwrap_forall().clone();
    }
    current
}

pub fn unaliased_cached<'d, F>(ty: &Type, lookup: F, cache: &mut FxHashMap<Type, Type>) -> Unaliased
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let mut current = ty.unwrap_forall().clone();
    let mut chain: Vec<Type> = Vec::new();
    let mut seen: FxHashSet<Type> = FxHashSet::default();
    let peeled = loop {
        if let Some(peeled) = cache.get(&current) {
            break peeled.clone();
        }
        let Type::Nominal {
            id,
            params,
            writable,
        } = &current
        else {
            break current;
        };
        let Some(target) = lookup(id.as_str())
            .and_then(|definition| definition.instantiate_alias_target(params, *writable))
        else {
            break current;
        };
        if !seen.insert(current.clone()) {
            return Unaliased(current);
        }
        chain.push(current);
        current = target.unwrap_forall().clone();
    };
    for link in chain {
        cache.insert(link, peeled.clone());
    }
    Unaliased(peeled)
}

pub fn receiver_shape<'d, F>(ty: &Type, lookup: F) -> Type
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let mut current = unalias(ty, &lookup);
    let mut seen: FxHashSet<Symbol> = FxHashSet::default();
    while current.is_ref() {
        let stripped = current.strip_refs();
        if let Type::Nominal { id, .. } = stripped.unwrap_forall()
            && !seen.insert(id.clone())
        {
            return stripped;
        }
        current = unalias(&stripped, &lookup);
    }
    current
}

/// Return the immediate underlying type of a nominal occurrence, instantiated
/// with that occurrence's type arguments.
pub fn underlying_type<'d, F>(ty: &Type, lookup: F) -> Option<Type>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let Type::Nominal {
        id,
        params,
        writable,
    } = ty.unwrap_forall()
    else {
        return None;
    };
    lookup(id.as_str())?.instantiate_underlying(params, *writable, &lookup)
}

/// Follow transparent aliases and newtype fields to their canonical
/// representation. The cycle guard also makes this safe for recovery types
/// built from invalid recursive declarations.
pub fn peel_underlying<'d, F>(ty: &Type, lookup: F) -> Type
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let mut current = ty.unwrap_forall().clone();
    let mut seen: FxHashSet<Symbol> = FxHashSet::default();
    while let Type::Nominal {
        id,
        params,
        writable,
    } = &current
    {
        let writable = *writable;
        if !seen.insert(id.clone()) {
            break;
        }
        let Some(underlying) = lookup(id.as_str())
            .and_then(|definition| definition.instantiate_underlying(params, writable, &lookup))
        else {
            break;
        };
        current = underlying.unwrap_forall().clone();
    }
    current
}

pub fn resolves_to_unknown<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    unalias(ty, lookup).is_unknown()
}

pub fn resolves_to_unit<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    unalias(ty, lookup).is_unit()
}

pub const PRELUDE_ERROR_ID: &str = "prelude.error";

pub fn is_reference<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    unalias(ty, lookup).is_ref()
}

pub fn points_to_ref<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let peeled = unalias(ty, &lookup);
    peeled.is_ref()
        && peeled
            .inner()
            .is_some_and(|inner| unalias(&inner, &lookup).is_ref())
}

pub fn is_option<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    unalias(ty, lookup).is_option()
}

pub fn is_partial<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    unalias(ty, lookup).is_partial()
}

pub fn is_tuple<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    matches!(unalias(ty, lookup), Type::Tuple(_))
}

pub fn ok_payload<'d, F>(ty: &Type, lookup: F) -> Type
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    unalias(ty, lookup).ok_type()
}

pub fn err_payload<'d, F>(ty: &Type, lookup: F) -> Type
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    unalias(ty, lookup).err_type()
}

pub fn is_option_or_result<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let peeled = unalias(ty, lookup);
    peeled.is_option() || peeled.is_result()
}

pub fn tuple_element_types<'d, F>(ty: &Type, lookup: F) -> Vec<Type>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    match unalias(ty, lookup) {
        Type::Tuple(elements) => elements,
        Type::Nominal { params, .. } => params.to_vec(),
        _ => Vec::new(),
    }
}

pub fn is_prelude_error<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    matches!(unalias(ty, lookup), Type::Nominal { id, .. } if id.as_str() == PRELUDE_ERROR_ID)
}

pub fn as_interface<'d, F>(ty: &Type, lookup: F) -> Option<Symbol>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let Type::Nominal { id, .. } = unalias(ty, &lookup) else {
        return None;
    };
    matches!(
        lookup(id.as_str()).map(|definition| &definition.body),
        Some(DefinitionBody::Interface { .. })
    )
    .then_some(id)
}

pub fn is_lisette_enum<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    matches!(unalias(ty, &lookup), Type::Nominal { id, .. }
    if !is_go_import(&id)
        && matches!(
            lookup(id.as_str()).map(|definition| &definition.body),
            Some(DefinitionBody::Enum { .. })
        ))
}

pub fn resolve_to_function_type<'d, F>(ty: &Type, lookup: F) -> Option<Type>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let resolved = unalias(ty, &lookup);
    if matches!(resolved, Type::Function(_)) {
        return Some(resolved);
    }
    underlying_type(&resolved, &lookup).filter(|underlying| matches!(underlying, Type::Function(_)))
}

pub fn contains_unknown<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    fn contains<'d, F>(ty: &Type, lookup: &F) -> bool
    where
        F: Fn(&str) -> Option<&'d Definition>,
    {
        let peeled = unalias(ty, lookup);
        peeled.is_unknown()
            || peeled
                .children()
                .into_iter()
                .any(|child| contains(child, lookup))
    }

    contains(ty, &lookup)
}

pub fn contains_write_permission<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    fn contains<'d, F>(ty: &Type, lookup: &F) -> bool
    where
        F: Fn(&str) -> Option<&'d Definition>,
    {
        let peeled = unalias(ty, lookup);
        peeled.is_writable()
            || peeled
                .children()
                .into_iter()
                .any(|child| contains(child, lookup))
    }

    contains(ty, &lookup)
}

/// Whether a parameter of this type grants the callee write permission over
/// the argument's storage.
pub fn parameter_grants_write<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    fn grants<'d, F>(ty: &Type, lookup: &F) -> bool
    where
        F: Fn(&str) -> Option<&'d Definition>,
    {
        match unalias(ty, lookup) {
            Type::Compound { args, writable, .. } => {
                writable || args.iter().any(|arg| grants(arg, lookup))
            }
            Type::Nominal {
                params, writable, ..
            } => writable || params.iter().any(|param| grants(param, lookup)),
            Type::Tuple(elements) => elements.iter().any(|element| grants(element, lookup)),
            Type::Array { element, .. } => grants(&element, lookup),
            _ => false,
        }
    }

    grants(ty, &lookup)
}

/// Alias-aware demotion. An occurrence whose alias hides permission demotes
/// by expansion to the demoted underlying type.
pub fn demoted<'d, F>(ty: &Type, lookup: &F) -> Type
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    match ty {
        Type::Nominal {
            id,
            params,
            writable: _,
        } => {
            let cleared = Type::Nominal {
                id: id.clone(),
                params: params.iter().map(|param| demoted(param, lookup)).collect(),
                writable: false,
            };
            let peeled = unalias(&cleared, lookup);
            if peeled != cleared && demotion_changes(&peeled, lookup) {
                demoted(&peeled, lookup)
            } else {
                cleared
            }
        }
        Type::Compound {
            kind,
            args,
            writable: _,
        } => Type::Compound {
            kind: *kind,
            args: args.iter().map(|arg| demoted(arg, lookup)).collect(),
            writable: false,
        },
        Type::Tuple(elements) => Type::Tuple(
            elements
                .iter()
                .map(|element| demoted(element, lookup))
                .collect(),
        ),
        Type::Array { length, element } => Type::Array {
            length: *length,
            element: Box::new(demoted(element, lookup)),
        },
        Type::Function(f) => f.rebuild(
            f.params.clone(),
            f.bounds.clone(),
            Box::new(demoted(&f.return_type, lookup)),
        ),
        Type::Forall { vars, body } => Type::Forall {
            vars: vars.clone(),
            body: Box::new(demoted(body, lookup)),
        },
        _ => ty.clone(),
    }
}

/// Whether `demoted` returns a different type. Must mirror `demoted`.
pub fn demotion_changes<'d, F>(ty: &Type, lookup: &F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    match ty {
        Type::Nominal {
            params, writable, ..
        } => {
            if *writable {
                return true;
            }
            let peeled = unalias(ty, lookup);
            if peeled != *ty {
                return demotion_changes(&peeled, lookup);
            }
            params.iter().any(|param| demotion_changes(param, lookup))
        }
        Type::Compound { args, writable, .. } => {
            *writable || args.iter().any(|arg| demotion_changes(arg, lookup))
        }
        Type::Tuple(elements) => elements
            .iter()
            .any(|element| demotion_changes(element, lookup)),
        Type::Array { element, .. } => demotion_changes(element, lookup),
        Type::Function(f) => demotion_changes(&f.return_type, lookup),
        Type::Forall { body, .. } => demotion_changes(body, lookup),
        _ => false,
    }
}

/// Whether a struct or enum declares a component that carries write permission.
pub fn declares_writable_components<'d, F>(id: &str, lookup: &F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    match lookup(id).map(|definition| &definition.body) {
        Some(DefinitionBody::Struct { fields, .. }) => fields
            .as_slice()
            .iter()
            .any(|field| demotion_changes(&field.ty, lookup)),
        Some(DefinitionBody::Enum { variants, .. }) => variants
            .iter()
            .flat_map(|variant| match &variant.fields {
                VariantFields::Unit => [].as_slice(),
                VariantFields::Tuple(fields) | VariantFields::Struct(fields) => fields,
            })
            .any(|field| demotion_changes(&field.ty, lookup)),
        _ => false,
    }
}

/// The pointee of a `mut Ref`, which is writable when its type declares writable components.
pub fn writable_ref_pointee<'d, F>(pointee: &Type, lookup: &F) -> Type
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    match unalias(pointee, lookup) {
        Type::Nominal {
            id,
            writable: false,
            ..
        } if declares_writable_components(id.as_str(), lookup) => pointee.clone().make_writable(),
        _ => pointee.clone(),
    }
}

pub fn simple_kind<'d, F>(ty: &Type, lookup: F) -> Option<SimpleKind>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    unalias(ty, lookup).as_simple()
}

pub fn underlying_simple_kind<'d, F>(ty: &Type, lookup: F) -> Option<SimpleKind>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    peel_underlying(ty, lookup).as_simple()
}

pub fn underlying_numeric_type<'d, F>(ty: &Type, lookup: F) -> Option<Type>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let underlying = peel_underlying(ty, lookup);
    underlying.is_numeric().then_some(underlying)
}

pub fn literal_adaptation_target<'d, F>(ty: &Type, lookup: F) -> Option<Type>
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    underlying_numeric_type(ty, &lookup).or_else(|| {
        (matches!(ty.unwrap_forall(), Type::Nominal { .. })
            && underlying_simple_kind(ty, &lookup) == Some(SimpleKind::Uintptr))
        .then_some(Type::Simple(SimpleKind::Uintptr))
    })
}

pub fn is_numeric_compatible_with<'d, F>(left: &Type, right: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    match (
        underlying_numeric_type(left, &lookup),
        underlying_numeric_type(right, &lookup),
    ) {
        (Some(left), Some(right)) => left.numeric_family() == right.numeric_family(),
        _ => false,
    }
}

pub fn is_named_numeric_type<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let ty = unalias(ty, &lookup);
    matches!(ty, Type::Nominal { .. })
        && underlying_type(&ty, &lookup).is_some()
        && underlying_numeric_type(&ty, lookup).is_some()
}

pub fn has_byte_or_rune_slice_underlying<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let peeled = peel_underlying(ty, &lookup);
    let Some((CompoundKind::Slice, [element])) = peeled.as_compound() else {
        return false;
    };
    matches!(
        unalias(element, &lookup).as_simple(),
        Some(SimpleKind::Byte | SimpleKind::Uint8 | SimpleKind::Rune)
    )
}

pub fn is_orderable<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    matches!(
        underlying_simple_kind(ty, lookup),
        Some(kind) if kind.is_ordered() || kind == SimpleKind::String
    )
}

/// True for Go's `cmp.Ordered` set: ints, floats, strings, parameters, and
/// named aliases over those types.
pub fn satisfies_ordered_constraint<'d, F>(ty: &Type, lookup: F) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let Some(kind) = underlying_simple_kind(ty, lookup) else {
        return matches!(ty.unwrap_forall(), Type::Parameter(_));
    };
    matches!(
        kind,
        SimpleKind::Int
            | SimpleKind::Int8
            | SimpleKind::Int16
            | SimpleKind::Int32
            | SimpleKind::Int64
            | SimpleKind::Uint
            | SimpleKind::Uint8
            | SimpleKind::Uint16
            | SimpleKind::Uint32
            | SimpleKind::Uint64
            | SimpleKind::Uintptr
            | SimpleKind::Byte
            | SimpleKind::Rune
            | SimpleKind::Float32
            | SimpleKind::Float64
            | SimpleKind::String
    )
}

/// True when the Go representation carries `nil`, so an `Option` over it
/// encodes `None` as `nil` instead of a tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoNilForm {
    Never,
    Pointer,
    Interface,
}

pub fn go_nil_form<'a>(ty: &Type, lookup: impl Fn(&str) -> Option<&'a Definition>) -> GoNilForm {
    let core = peel_underlying(ty, &lookup);
    if let Type::Nominal { id, .. } = &core {
        return if matches!(lookup(id.as_str()), Some(d) if matches!(d.body, DefinitionBody::Interface { .. }))
        {
            GoNilForm::Interface
        } else {
            GoNilForm::Never
        };
    }
    let pointer = core.is_ref()
        || matches!(core, Type::Function(_))
        || core.is_map()
        || core.is_channel()
        || core.is_native(CompoundKind::Sender)
        || core.is_receiver();
    if pointer {
        GoNilForm::Pointer
    } else {
        GoNilForm::Never
    }
}

pub fn is_nilable_go_type<'a>(ty: &Type, lookup: impl Fn(&str) -> Option<&'a Definition>) -> bool {
    go_nil_form(ty, lookup) != GoNilForm::Never
}

/// Whether a Go `Partial` value can be nil, which makes the bare `Err` reachable.
pub fn partial_ok_is_nilable<'a>(
    ty: &Type,
    lookup: impl Fn(&str) -> Option<&'a Definition>,
) -> bool {
    is_nilable_go_type(ty, &lookup) || unalias(ty, &lookup).is_slice()
}

/// Walk an alias chain by id alone (for example during Go-name resolution).
pub fn unalias_id<F>(id: &str, next_alias: F) -> String
where
    F: Fn(&str) -> Option<String>,
{
    let mut current = id.to_string();
    let mut seen: Vec<String> = Vec::new();
    loop {
        if seen.iter().any(|s| s == &current) {
            return current;
        }
        let Some(next) = next_alias(&current) else {
            return current;
        };
        seen.push(current);
        current = next;
    }
}

impl Type {
    pub fn unwrap_forall(&self) -> &Type {
        match self {
            Type::Forall { body, .. } => body.as_ref(),
            other => other,
        }
    }

    pub fn as_function_type(&self) -> Option<&FunctionType> {
        match self.unwrap_forall() {
            Type::Function(f) => Some(f),
            _ => None,
        }
    }

    pub fn ref_depth(&self) -> usize {
        match self.is_ref().then(|| self.inner()).flatten() {
            Some(inner) => 1 + inner.ref_depth(),
            None => 0,
        }
    }

    pub fn strip_refs(&self) -> Type {
        if self.is_ref() {
            return self.inner().expect("ref type must have inner").strip_refs();
        }

        self.clone()
    }

    pub fn with_receiver_placeholder(self) -> Type {
        match self {
            Type::Function(f) => {
                let f = Arc::try_unwrap(f).unwrap_or_else(|arc| (*arc).clone());
                let mut new_params = vec![FunctionParameter::new(Type::ReceiverPlaceholder)];
                new_params.extend(f.params);

                Type::function(new_params, f.bounds, f.return_type)
            }
            _ => unreachable!(
                "with_receiver_placeholder called on non-function type: {:?}",
                self
            ),
        }
    }

    pub fn remove_vars(types: &[&Type]) -> (Vec<Type>, Vec<EcoString>) {
        let mut vars = FxHashMap::default();
        let types = types
            .iter()
            .map(|v| Self::remove_vars_impl(v, &mut vars))
            .collect();

        (types, vars.into_values().collect())
    }

    fn remove_vars_impl(ty: &Type, vars: &mut FxHashMap<u32, EcoString>) -> Type {
        match ty {
            Type::Nominal {
                id: name,
                params: args,
                writable,
            } => Type::Nominal {
                id: name.clone(),
                params: args
                    .iter()
                    .map(|a| Self::remove_vars_impl(a, vars))
                    .collect(),
                writable: *writable,
            },

            Type::Function(f) => Type::function(
                f.params
                    .iter()
                    .map(|param| param.with_type(Self::remove_vars_impl(&param.ty, vars)))
                    .collect(),
                f.bounds
                    .iter()
                    .map(|b| Bound {
                        param_name: b.param_name.clone(),
                        generic: Self::remove_vars_impl(&b.generic, vars),
                        ty: Self::remove_vars_impl(&b.ty, vars),
                    })
                    .collect(),
                Self::remove_vars_impl(&f.return_type, vars).into(),
            ),

            Type::Var { id, hint } => match vars.get(&id.index()) {
                Some(g) => Type::Parameter(g.clone()),
                None => {
                    let name: EcoString = hint
                        .clone()
                        .unwrap_or_else(|| alpha_index(vars.len()).into());

                    vars.insert(id.index(), name.clone());
                    Type::Parameter(name)
                }
            },

            Type::Forall { body, .. } => Self::remove_vars_impl(body, vars),
            Type::Tuple(elements) => Type::Tuple(
                elements
                    .iter()
                    .map(|e| Self::remove_vars_impl(e, vars))
                    .collect(),
            ),
            Type::Compound {
                kind,
                args,
                writable,
            } => Type::Compound {
                kind: *kind,
                writable: *writable,
                args: args
                    .iter()
                    .map(|a| Self::remove_vars_impl(a, vars))
                    .collect(),
            },
            Type::Array { length, element } => Type::Array {
                length: *length,
                element: Box::new(Self::remove_vars_impl(element, vars)),
            },
            Type::Simple(_) | Type::Parameter(_) => ty.clone(),
            Type::Never
            | Type::Uninferred
            | Type::Ignored
            | Type::Error(_)
            | Type::ImportNamespace(_)
            | Type::ReceiverPlaceholder => ty.clone(),
        }
    }

    pub fn contains_type(&self, target: &Type) -> bool {
        self == target
            || self
                .children()
                .into_iter()
                .any(|child| child.contains_type(target))
    }
}

impl Type {
    pub fn numeric_family(&self) -> Option<NumericFamily> {
        self.as_simple()?.numeric_family()
    }
}

/// 0 → "A", 25 → "Z", 26 → "AA", 27 → "AB", ... (bijective base-26 over A-Z).
fn alpha_index(idx: usize) -> String {
    let mut s = String::new();
    let mut n = idx + 1;
    while n > 0 {
        n -= 1;
        s.insert(0, (b'A' + (n % 26) as u8) as char);
        n /= 26;
    }
    s
}

pub fn method_receiver_substitution(
    receiver_ty: &Type,
    concrete_ty: &Type,
) -> Option<SubstitutionMap> {
    let receiver = receiver_ty.strip_refs();
    let concrete = concrete_ty.strip_refs();
    let (
        Type::Nominal {
            id: receiver_id,
            params: receiver_params,
            ..
        },
        Type::Nominal {
            id: concrete_id,
            params: concrete_params,
            ..
        },
    ) = (&receiver, &concrete)
    else {
        return None;
    };
    if receiver_id != concrete_id || receiver_params.len() != concrete_params.len() {
        return None;
    }

    receiver_params
        .iter()
        .zip(concrete_params)
        .map(|(receiver_param, concrete_param)| {
            let Type::Parameter(name) = receiver_param else {
                return None;
            };
            Some((name.clone(), concrete_param.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    use std::iter;

    fn hash(ty: &Type) -> u64 {
        let mut state = DefaultHasher::new();
        ty.hash(&mut state);
        state.finish()
    }

    #[test]
    fn error_type_equals_itself() {
        let nominal_over_error = || Type::Nominal {
            id: Symbol::from_parts(PRELUDE_PACKAGE_ID, "Option"),
            params: vec![Type::Error(ErrorReported::unchecked())].into(),
            writable: false,
        };

        assert_eq!(
            Type::Error(ErrorReported::unchecked()),
            Type::Error(ErrorReported::unchecked())
        );
        assert_eq!(nominal_over_error(), nominal_over_error());
    }

    #[test]
    fn function_equality_ignores_param_names() {
        let named = Type::function(
            vec![FunctionParameter::named(Type::int(), Some("width".into()))],
            vec![],
            Box::new(Type::bool()),
        );
        let differently_named = Type::function(
            vec![FunctionParameter::named(Type::int(), Some("height".into()))],
            vec![],
            Box::new(Type::bool()),
        );
        let unnamed = Type::function(
            vec![FunctionParameter::new(Type::int())],
            vec![],
            Box::new(Type::bool()),
        );

        assert_eq!(named, differently_named);
        assert_eq!(named, unnamed);
    }

    #[test]
    fn equal_function_types_have_equal_hashes() {
        let named = Type::function(
            vec![FunctionParameter::named(Type::int(), Some("width".into()))],
            vec![],
            Box::new(Type::bool()),
        );
        let unnamed = Type::function(
            vec![FunctionParameter::new(Type::int())],
            vec![],
            Box::new(Type::bool()),
        );

        assert_eq!(hash(&named), hash(&unnamed));
    }

    #[test]
    fn equal_type_variables_have_equal_hashes() {
        let named = Type::Var {
            id: TypeVarId::new(1),
            hint: Some("value".into()),
        };
        let unnamed = Type::Var {
            id: TypeVarId::new(1),
            hint: None,
        };

        assert_eq!(hash(&named), hash(&unnamed));
    }

    #[test]
    fn signature_queries_ignore_function_bound_types() {
        let variable = Type::Var {
            id: TypeVarId::new(1),
            hint: Some("value".into()),
        };
        let signature = Type::function(
            vec![FunctionParameter::new(Type::int())],
            vec![Bound {
                param_name: "T".into(),
                generic: variable.clone(),
                ty: Type::Tuple(vec![
                    variable.clone(),
                    Type::Error(ErrorReported::unchecked()),
                ]),
            }],
            Box::new(Type::bool()),
        );
        let mut variables = Vec::new();
        signature.collect_unbound_variables(&mut variables);

        assert!(!signature.contains_error());
        assert!(!signature.has_unbound_variables());
        assert!(!signature.contains_type(&variable));
        assert!(!signature.contains_type(&Type::Error(ErrorReported::unchecked())));
        assert!(variables.is_empty());
    }

    #[test]
    fn unbound_variables_preserve_occurrence_order_through_quantified_signatures() {
        let first = Type::Var {
            id: TypeVarId::new(1),
            hint: Some("first".into()),
        };
        let second = Type::Var {
            id: TypeVarId::new(2),
            hint: Some("second".into()),
        };
        let signature = Type::Forall {
            vars: vec!["T".into()],
            body: Box::new(Type::function(
                vec![
                    FunctionParameter::new(Type::Tuple(vec![first.clone(), second.clone()])),
                    FunctionParameter::new(unhinted_var(3)),
                ],
                vec![],
                Box::new(first),
            )),
        };
        let mut variables = Vec::new();
        signature.collect_unbound_variables(&mut variables);

        assert_eq!(
            variables,
            vec![TypeVarId::new(1), TypeVarId::new(2), TypeVarId::new(1)],
        );
        assert!(signature.has_unbound_variables());
        assert!(signature.contains_type(&second));
        assert!(signature.contains_type(&signature));
    }

    #[test]
    fn signature_queries_find_errors_in_nested_return_types() {
        let signature = Type::function(
            vec![FunctionParameter::new(Type::int())],
            vec![],
            Box::new(Type::Array {
                length: 1,
                element: Box::new(Type::Error(ErrorReported::unchecked())),
            }),
        );

        assert!(signature.contains_error());
        assert!(signature.contains_type(&Type::Error(ErrorReported::unchecked())));
    }

    #[test]
    fn alpha_index_single() {
        assert_eq!(alpha_index(0), "A");
        assert_eq!(alpha_index(5), "F");
        assert_eq!(alpha_index(25), "Z");
    }

    #[test]
    fn alpha_index_double() {
        assert_eq!(alpha_index(26), "AA");
        assert_eq!(alpha_index(27), "AB");
        assert_eq!(alpha_index(51), "AZ");
        assert_eq!(alpha_index(52), "BA");
        assert_eq!(alpha_index(701), "ZZ");
    }

    #[test]
    fn alpha_index_triple() {
        assert_eq!(alpha_index(702), "AAA");
    }

    fn unhinted_var(id: u32) -> Type {
        Type::Var {
            id: TypeVarId::new(id),
            hint: None,
        }
    }

    #[test]
    fn remove_vars_handles_more_than_six_unhinted_vars() {
        let func = Type::function(
            (0..6)
                .map(unhinted_var)
                .map(FunctionParameter::new)
                .collect(),
            vec![],
            Box::new(unhinted_var(6)),
        );

        let (resolved, generics) = Type::remove_vars(&[&func]);

        assert_eq!(generics.len(), 7);
        let Type::Function(f) = &resolved[0] else {
            panic!("expected function type");
        };
        let names: Vec<_> = f
            .params
            .iter()
            .map(|param| &param.ty)
            .chain(iter::once(f.return_type.as_ref()))
            .map(|p| match p {
                Type::Parameter(name) => name.to_string(),
                other => panic!("expected parameter, got {:?}", other),
            })
            .collect();
        assert_eq!(names, vec!["A", "B", "C", "D", "E", "F", "G"]);
    }

    #[test]
    fn remove_vars_handles_dozens_of_unhinted_vars() {
        let params: Vec<Type> = (0..30).map(unhinted_var).collect();
        let func = Type::function(
            params.iter().cloned().map(FunctionParameter::new).collect(),
            vec![],
            Box::new(Type::Simple(SimpleKind::Unit)),
        );
        let (_, generics) = Type::remove_vars(&[&func]);
        assert_eq!(generics.len(), 30);
    }
}
