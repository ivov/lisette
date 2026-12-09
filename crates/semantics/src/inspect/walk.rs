use diagnostics::LocalSink;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{BindingId, Expression, Pattern, PatternSite, Span};
use syntax::constant::evaluation;
use syntax::constant::evaluation::{Constant, ConstantSource};
use syntax::program::{Definition, File, Package};

use crate::model::store::Store;
use crate::settle::freeze::FrozenFacts;

pub(super) struct FileVisitState<'a> {
    pub(super) store: &'a Store,
    pub(super) facts: &'a FrozenFacts,
    package: &'a Package,
    file: &'a File,
    pub(super) sink: &'a LocalSink,
    claimed_spans: FxHashSet<(ClaimKind, Span)>,
    local_constants: FxHashMap<BindingId, Constant>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum ClaimKind {
    AlwaysTrueDisjunction,
    CollapsibleMatch,
    ConstantOverflow,
    ImpossibleComparison,
    MapKey,
    MinMax,
    OutOfDomain,
    RedundantClosure,
    RestOnlyPattern,
}

impl<'a> FileVisitState<'a> {
    pub(super) fn new(
        store: &'a Store,
        facts: &'a FrozenFacts,
        package: &'a Package,
        file: &'a File,
        sink: &'a LocalSink,
    ) -> Self {
        Self {
            store,
            facts,
            package,
            file,
            sink,
            claimed_spans: FxHashSet::default(),
            local_constants: FxHashMap::default(),
        }
    }

    pub(super) fn insert_local_constant(&mut self, expression: &Expression) {
        if let Expression::Const {
            binding: Some(binding),
            expression,
            ty,
            ..
        } = expression
            && let Some(initializer) = expression.value()
            && let Some(constant) = evaluation::local_constant(initializer, ty, self)
        {
            self.local_constants.insert(*binding, constant);
        }
    }

    pub(super) fn package_id(&self) -> &str {
        &self.package.id
    }

    pub(super) fn source(&self) -> &str {
        &self.file.source
    }

    pub(super) fn is_typedef_file(&self) -> bool {
        self.file.is_d_lis()
    }

    pub(super) fn is_test(&self) -> bool {
        self.file.is_test()
    }

    pub(super) fn is_claimed(&self, kind: ClaimKind, span: &Span) -> bool {
        self.claimed_spans.contains(&(kind, *span))
    }

    pub(super) fn claim(&mut self, kind: ClaimKind, span: Span) {
        self.claimed_spans.insert((kind, span));
    }
}

impl ConstantSource for FileVisitState<'_> {
    fn definition(&self, qualified_name: &str) -> Option<&Definition> {
        self.store.get_definition(qualified_name)
    }

    fn local_constant(&self, binding: BindingId) -> Option<Constant> {
        self.local_constants.get(&binding).cloned()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum FunctionRole<'a> {
    InterfaceMethod {
        is_public: bool,
    },
    ImplMethod {
        type_name: &'a str,
    },
    #[default]
    Free,
}

macro_rules! apply_expression_checks {
    ($expression:expr, $state:expr, $(($check:path, &[$($kind:ident),+ $(,)?] $(,)?)),* $(,)?) => {
        $(
            if matches!($expression, $(syntax::ast::Expression::$kind { .. })|+) {
                $check($expression, $state);
            }
        )*
    };
}

pub(super) use apply_expression_checks;

macro_rules! apply_pattern_checks {
    ($pattern:expr, $state:expr, $(($check:path, &[$($kind:ident),+ $(,)?] $(,)?)),* $(,)?) => {
        $(
            if matches!($pattern, $(syntax::ast::Pattern::$kind { .. })|+) {
                $check($pattern, $state);
            }
        )*
    };
}

pub(super) use apply_pattern_checks;

pub(super) fn walk_ast<'a, E, P>(
    ast: &'a [Expression],
    expression_visitor: &mut E,
    pattern_visitor: &mut P,
) where
    E: FnMut(&Expression, FunctionRole<'a>),
    P: FnMut(&Pattern, PatternSite),
{
    walk_ast_with_exit(
        ast,
        &mut (),
        &mut |expression, role, ()| expression_visitor(expression, role),
        &mut |pattern, site, ()| pattern_visitor(pattern, site),
        &mut |_, _, _| {},
    );
}

pub(super) fn walk_ast_with_exit<'a, C, E, P, X>(
    ast: &'a [Expression],
    state: &mut C,
    expression_visitor: &mut E,
    pattern_visitor: &mut P,
    expression_exit_visitor: &mut X,
) where
    E: FnMut(&'a Expression, FunctionRole<'a>, &mut C),
    P: FnMut(&'a Pattern, PatternSite, &mut C),
    X: FnMut(&'a Expression, FunctionRole<'a>, &mut C),
{
    for expression in ast {
        walk_node(
            expression,
            FunctionRole::Free,
            state,
            expression_visitor,
            pattern_visitor,
            expression_exit_visitor,
        );
    }
}

fn walk_node<'a, C, E, P, X>(
    expression: &'a Expression,
    role: FunctionRole<'a>,
    state: &mut C,
    expression_visitor: &mut E,
    pattern_visitor: &mut P,
    expression_exit_visitor: &mut X,
) where
    E: FnMut(&'a Expression, FunctionRole<'a>, &mut C),
    P: FnMut(&'a Pattern, PatternSite, &mut C),
    X: FnMut(&'a Expression, FunctionRole<'a>, &mut C),
{
    expression_visitor(expression, role, state);

    expression.introduced_patterns(|pattern, site| {
        walk_pattern(pattern, site, state, pattern_visitor);
    });

    let child_role = match expression {
        Expression::Interface { visibility, .. } => FunctionRole::InterfaceMethod {
            is_public: visibility.is_public(),
        },
        Expression::ImplBlock { receiver_name, .. } => FunctionRole::ImplMethod {
            type_name: receiver_name.as_str(),
        },
        _ => FunctionRole::Free,
    };

    expression.for_each_child(|child| {
        walk_node(
            child,
            child_role,
            state,
            expression_visitor,
            pattern_visitor,
            expression_exit_visitor,
        );
    });
    expression_exit_visitor(expression, role, state);
}

fn walk_pattern<'a, C, F: FnMut(&'a Pattern, PatternSite, &mut C)>(
    pattern: &'a Pattern,
    site: PatternSite,
    state: &mut C,
    visitor: &mut F,
) {
    visitor(pattern, site, state);

    match pattern {
        Pattern::Literal { .. }
        | Pattern::Unit { .. }
        | Pattern::WildCard { .. }
        | Pattern::Identifier { .. } => {}

        Pattern::EnumVariant { fields, .. } => {
            for field in fields {
                walk_pattern(field, site, state, visitor);
            }
        }

        Pattern::Struct { fields, .. } => {
            for field in fields {
                walk_pattern(&field.value, site, state, visitor);
            }
        }

        Pattern::Tuple { elements, .. } => {
            for element in elements {
                walk_pattern(element, site, state, visitor);
            }
        }

        Pattern::Slice { prefix, .. } => {
            for p in prefix {
                walk_pattern(p, site, state, visitor);
            }
        }

        Pattern::Or { patterns, .. } => {
            for p in patterns {
                walk_pattern(p, site, state, visitor);
            }
        }

        Pattern::AsBinding { pattern, .. } => {
            walk_pattern(pattern, site, state, visitor);
        }
    }
}
