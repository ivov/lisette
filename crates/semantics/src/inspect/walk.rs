use diagnostics::LocalSink;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{BindingId, Expression, MatchArm, Pattern, SelectArm, Span};
use syntax::constant::{self, Constant, ConstantSource};
use syntax::program::{Definition, File, Package};
use syntax::types::Type;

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
    unaliased_cache: FxHashMap<Type, Type>,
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
            unaliased_cache: FxHashMap::default(),
        }
    }

    pub(super) fn unalias(&mut self, ty: &Type) -> Type {
        self.store
            .unaliased_cached(ty, &mut self.unaliased_cache)
            .into_type()
    }

    pub(super) fn insert_local_constant(&mut self, expression: &Expression) {
        if let Expression::Const {
            binding: Some(binding),
            expression,
            ty,
            ..
        } = expression
            && let Some(initializer) = expression.value()
            && let Some(constant) = constant::local_constant(initializer, ty, self)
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
pub(super) enum PatternRole {
    Parameter,
    #[default]
    Binding,
    GuardedArm,
}

fn arm_role(arm: &MatchArm) -> PatternRole {
    if arm.has_guard() {
        PatternRole::GuardedArm
    } else {
        PatternRole::Binding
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

pub(super) fn walk_ast_with_checks<'a, E, P>(
    ast: &'a [Expression],
    state: &mut FileVisitState<'a>,
    expression_checks: E,
    pattern_checks: P,
) where
    E: Fn(&Expression, &mut FileVisitState<'a>, FunctionRole<'a>),
    P: Fn(&Pattern, &mut FileVisitState<'a>, PatternRole),
{
    walk_ast_with_exit(
        ast,
        state,
        &mut |expression, role, state| {
            expression_checks(expression, state, role);
        },
        &mut |pattern, role, state| {
            pattern_checks(pattern, state, role);
        },
        &mut |_, _, _| {},
    );
}

pub(super) fn walk_ast<'a, E, P>(
    ast: &'a [Expression],
    expression_visitor: &mut E,
    pattern_visitor: &mut P,
) where
    E: FnMut(&Expression, FunctionRole<'a>),
    P: FnMut(&Pattern, PatternRole),
{
    walk_ast_with_exit(
        ast,
        &mut (),
        &mut |expression, role, ()| expression_visitor(expression, role),
        &mut |pattern, role, ()| pattern_visitor(pattern, role),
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
    P: FnMut(&'a Pattern, PatternRole, &mut C),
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
    P: FnMut(&'a Pattern, PatternRole, &mut C),
    X: FnMut(&'a Expression, FunctionRole<'a>, &mut C),
{
    expression_visitor(expression, role, state);

    match expression {
        Expression::Function { params, .. } | Expression::Lambda { params, .. } => {
            for param in params {
                walk_pattern(
                    &param.pattern,
                    PatternRole::Parameter,
                    state,
                    pattern_visitor,
                );
            }
        }
        Expression::Let { binding, .. } | Expression::For { binding, .. } => {
            walk_pattern(
                &binding.pattern,
                PatternRole::Binding,
                state,
                pattern_visitor,
            );
        }
        Expression::IfLet { pattern, .. } | Expression::WhileLet { pattern, .. } => {
            walk_pattern(pattern, PatternRole::Binding, state, pattern_visitor);
        }
        Expression::Match { arms, .. } => {
            for arm in arms {
                walk_pattern(&arm.pattern, arm_role(arm), state, pattern_visitor);
            }
        }
        Expression::Select { arms, .. } => {
            for arm in arms {
                match arm {
                    SelectArm::Receive { binding, .. } => {
                        walk_pattern(binding, PatternRole::Binding, state, pattern_visitor);
                    }
                    SelectArm::MatchReceive {
                        arms: match_arms, ..
                    } => {
                        for match_arm in match_arms {
                            walk_pattern(
                                &match_arm.pattern,
                                arm_role(match_arm),
                                state,
                                pattern_visitor,
                            );
                        }
                    }
                    SelectArm::Send { .. } | SelectArm::WildCard { .. } => {}
                }
            }
        }
        _ => {}
    }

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

fn walk_pattern<'a, C, F: FnMut(&'a Pattern, PatternRole, &mut C)>(
    pattern: &'a Pattern,
    role: PatternRole,
    state: &mut C,
    visitor: &mut F,
) {
    visitor(pattern, role, state);

    match pattern {
        Pattern::Literal { .. }
        | Pattern::Unit { .. }
        | Pattern::WildCard { .. }
        | Pattern::Identifier { .. } => {}

        Pattern::EnumVariant { fields, .. } => {
            for field in fields {
                walk_pattern(field, role, state, visitor);
            }
        }

        Pattern::Struct { fields, .. } => {
            for field in fields {
                walk_pattern(&field.value, role, state, visitor);
            }
        }

        Pattern::Tuple { elements, .. } => {
            for element in elements {
                walk_pattern(element, role, state, visitor);
            }
        }

        Pattern::Slice { prefix, .. } => {
            for p in prefix {
                walk_pattern(p, role, state, visitor);
            }
        }

        Pattern::Or { patterns, .. } => {
            for p in patterns {
                walk_pattern(p, role, state, visitor);
            }
        }

        Pattern::AsBinding { pattern, .. } => {
            walk_pattern(pattern, role, state, visitor);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::facts::Facts;
    use crate::settle::freeze::{ObligationReport, report_obligations_and_split_facts};

    #[test]
    fn claims_only_suppress_their_own_diagnostic_family() {
        let store = Store::new();
        let sink = LocalSink::new();
        let facts = report_obligations_and_split_facts(
            Facts::new(Default::default()),
            &store,
            &sink,
            ObligationReport::Skip,
        );
        let package = Package::new("main");
        let file = File::new_cached("main", "main.lis", "main.lis", "", 0);
        let mut state = FileVisitState::new(&store, &facts, &package, &file, &sink);
        let span = Span::new(0, 0, 1);

        state.claim(ClaimKind::MinMax, span);

        assert!(!state.is_claimed(ClaimKind::MapKey, &span));
    }
}
