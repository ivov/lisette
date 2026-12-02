use diagnostics::LocalSink;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{BindingId, Expression, MatchArm, Pattern, SelectArm, Span};
use syntax::constant::{self, Constant, ConstantSource};
use syntax::program::{Definition, File, Package};
use syntax::types::Type;

use semantics::FrozenFacts;
use semantics::store::Store;

pub(crate) struct NodeCtx<'a> {
    pub store: &'a Store,
    pub facts: &'a FrozenFacts,
    package: &'a Package,
    file: &'a File,
    pub sink: &'a LocalSink,
    claimed_spans: FxHashSet<(ClaimKind, Span)>,
    local_constants: FxHashMap<BindingId, Constant>,
    alias_targets: FxHashMap<Type, Type>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ClaimKind {
    AlwaysTrueDisjunction,
    CollapsibleMatch,
    ConstantOverflow,
    ImpossibleComparison,
    MapKey,
    MinMax,
    OutOfDomain,
    RedundantClosure,
}

impl<'a> NodeCtx<'a> {
    pub fn new(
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
            alias_targets: FxHashMap::default(),
        }
    }

    pub fn unalias(&mut self, ty: &Type) -> Type {
        self.store
            .unaliased_cached(ty, &mut self.alias_targets)
            .into_type()
    }

    pub fn record_local_constant(&mut self, expression: &Expression) {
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

    pub fn evaluate(&self, expression: &Expression) -> constant::Evaluation {
        constant::evaluate(expression, self)
    }

    pub fn package_id(&self) -> &str {
        &self.package.id
    }

    pub fn source(&self) -> &str {
        &self.file.source
    }

    pub fn is_d_lis(&self) -> bool {
        self.file.is_d_lis()
    }

    pub fn is_test(&self) -> bool {
        self.file.is_test()
    }

    pub fn is_claimed(&self, kind: ClaimKind, span: &Span) -> bool {
        self.claimed_spans.contains(&(kind, *span))
    }

    pub fn claim(&mut self, kind: ClaimKind, span: Span) {
        self.claimed_spans.insert((kind, span));
    }
}

impl ConstantSource for NodeCtx<'_> {
    fn definition(&self, qualified_name: &str) -> Option<&Definition> {
        self.store.get_definition(qualified_name)
    }

    fn local_constant(&self, binding: BindingId) -> Option<Constant> {
        self.local_constants.get(&binding).cloned()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PatternRole {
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
pub enum FunctionRole<'a> {
    InterfaceMethod {
        public: bool,
    },
    ImplMethod {
        type_name: &'a str,
    },
    #[default]
    Free,
}

macro_rules! apply_expression_checks {
    ($expression:expr, $ctx:expr, $(($check:path, &[$($kind:ident),+ $(,)?] $(,)?)),* $(,)?) => {
        $(
            if matches!($expression, $(syntax::ast::Expression::$kind { .. })|+) {
                $check($expression, $ctx);
            }
        )*
    };
}

pub(crate) use apply_expression_checks;

macro_rules! apply_pattern_checks {
    ($pattern:expr, $ctx:expr, $(($check:path, &[$($kind:ident),+ $(,)?] $(,)?)),* $(,)?) => {
        $(
            if matches!($pattern, $(syntax::ast::Pattern::$kind { .. })|+) {
                $check($pattern, $ctx);
            }
        )*
    };
}

pub(crate) use apply_pattern_checks;

pub(crate) fn walk_nodes<'a, E, P>(
    ast: &'a [Expression],
    ctx: &mut NodeCtx<'a>,
    expression_checks: E,
    pattern_checks: P,
) where
    E: Fn(&Expression, &mut NodeCtx<'a>, FunctionRole<'a>),
    P: Fn(&Pattern, &mut NodeCtx<'a>, PatternRole),
{
    visit_ast_with(
        ast,
        ctx,
        &mut |expression, role, ctx| {
            expression_checks(expression, ctx, role);
        },
        &mut |pattern, role, ctx| {
            pattern_checks(pattern, ctx, role);
        },
        &mut |_, _, _| {},
    );
}

pub(crate) fn walk_nodes_with_exit<'a, C, E, P, X>(
    ast: &'a [Expression],
    ctx: &mut C,
    mut expression_visitor: E,
    mut pattern_visitor: P,
    mut expression_exit_visitor: X,
) where
    E: FnMut(&'a Expression, FunctionRole<'a>, &mut C),
    P: FnMut(&'a Pattern, PatternRole, &mut C),
    X: FnMut(&'a Expression, FunctionRole<'a>, &mut C),
{
    visit_ast_with(
        ast,
        ctx,
        &mut expression_visitor,
        &mut pattern_visitor,
        &mut expression_exit_visitor,
    );
}

pub fn visit_ast<'a, E, P>(
    ast: &'a [Expression],
    expression_visitor: &mut E,
    pattern_visitor: &mut P,
) where
    E: FnMut(&Expression, FunctionRole<'a>),
    P: FnMut(&Pattern, PatternRole),
{
    visit_ast_with(
        ast,
        &mut (),
        &mut |expression, role, ()| expression_visitor(expression, role),
        &mut |pattern, role, ()| pattern_visitor(pattern, role),
        &mut |_, _, _| {},
    );
}

fn visit_ast_with<'a, C, E, P, X>(
    ast: &'a [Expression],
    ctx: &mut C,
    expression_visitor: &mut E,
    pattern_visitor: &mut P,
    expression_exit_visitor: &mut X,
) where
    E: FnMut(&'a Expression, FunctionRole<'a>, &mut C),
    P: FnMut(&'a Pattern, PatternRole, &mut C),
    X: FnMut(&'a Expression, FunctionRole<'a>, &mut C),
{
    for expression in ast {
        visit_node(
            expression,
            FunctionRole::Free,
            ctx,
            expression_visitor,
            pattern_visitor,
            expression_exit_visitor,
        );
    }
}

fn visit_node<'a, C, E, P, X>(
    expression: &'a Expression,
    role: FunctionRole<'a>,
    ctx: &mut C,
    expression_visitor: &mut E,
    pattern_visitor: &mut P,
    expression_exit_visitor: &mut X,
) where
    E: FnMut(&'a Expression, FunctionRole<'a>, &mut C),
    P: FnMut(&'a Pattern, PatternRole, &mut C),
    X: FnMut(&'a Expression, FunctionRole<'a>, &mut C),
{
    expression_visitor(expression, role, ctx);

    match expression {
        Expression::Function { params, .. } | Expression::Lambda { params, .. } => {
            for param in params {
                visit_pattern(&param.pattern, PatternRole::Parameter, ctx, pattern_visitor);
            }
        }
        Expression::Let { binding, .. } | Expression::For { binding, .. } => {
            visit_pattern(&binding.pattern, PatternRole::Binding, ctx, pattern_visitor);
        }
        Expression::IfLet { pattern, .. } | Expression::WhileLet { pattern, .. } => {
            visit_pattern(pattern, PatternRole::Binding, ctx, pattern_visitor);
        }
        Expression::Match { arms, .. } => {
            for arm in arms {
                visit_pattern(&arm.pattern, arm_role(arm), ctx, pattern_visitor);
            }
        }
        Expression::Select { arms, .. } => {
            for arm in arms {
                match arm {
                    SelectArm::Receive { binding, .. } => {
                        visit_pattern(binding, PatternRole::Binding, ctx, pattern_visitor);
                    }
                    SelectArm::MatchReceive {
                        arms: match_arms, ..
                    } => {
                        for match_arm in match_arms {
                            visit_pattern(
                                &match_arm.pattern,
                                arm_role(match_arm),
                                ctx,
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
            public: visibility.is_public(),
        },
        Expression::ImplBlock { receiver_name, .. } => FunctionRole::ImplMethod {
            type_name: receiver_name.as_str(),
        },
        _ => FunctionRole::Free,
    };
    expression.for_each_child(|child| {
        visit_node(
            child,
            child_role,
            ctx,
            expression_visitor,
            pattern_visitor,
            expression_exit_visitor,
        );
    });
    expression_exit_visitor(expression, role, ctx);
}

fn visit_pattern<'a, C, F: FnMut(&'a Pattern, PatternRole, &mut C)>(
    pattern: &'a Pattern,
    role: PatternRole,
    ctx: &mut C,
    visitor: &mut F,
) {
    visitor(pattern, role, ctx);

    match pattern {
        Pattern::Literal { .. }
        | Pattern::Unit { .. }
        | Pattern::WildCard { .. }
        | Pattern::Identifier { .. } => {}

        Pattern::EnumVariant { fields, .. } => {
            for field in fields {
                visit_pattern(field, role, ctx, visitor);
            }
        }

        Pattern::Struct { fields, .. } => {
            for field in fields {
                visit_pattern(&field.value, role, ctx, visitor);
            }
        }

        Pattern::Tuple { elements, .. } => {
            for element in elements {
                visit_pattern(element, role, ctx, visitor);
            }
        }

        Pattern::Slice { prefix, .. } => {
            for p in prefix {
                visit_pattern(p, role, ctx, visitor);
            }
        }

        Pattern::Or { patterns, .. } => {
            for p in patterns {
                visit_pattern(p, role, ctx, visitor);
            }
        }

        Pattern::AsBinding { pattern, .. } => {
            visit_pattern(pattern, role, ctx, visitor);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use semantics::facts::Facts;
    use semantics::{ObligationReport, report_obligations_and_split_facts};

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
        let mut ctx = NodeCtx::new(&store, &facts, &package, &file, &sink);
        let span = Span::new(0, 0, 1);

        ctx.claim(ClaimKind::MinMax, span);

        assert!(!ctx.is_claimed(ClaimKind::MapKey, &span));
    }
}
