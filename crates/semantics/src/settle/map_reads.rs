use diagnostics::infer::MapReadNoZeroCause;
use ecow::EcoString;
use syntax::ast::{Expression, Span};
use syntax::program::DefinitionBody;
use syntax::types::{CompoundKind, Type};

use crate::infer::core::context::InferCtx;
use crate::types::zero::{self, MapZero, NoZeroReason};

pub(crate) fn check_map_bracket_reads(ctx: &InferCtx<'_>, items: &[Expression]) {
    let mut checker = MapReadChecker {
        ctx,
        bounds: Vec::new(),
    };
    for item in items {
        checker.walk_map_bracket_reads(item, false);
    }
}

struct MapReadChecker<'c, 'a> {
    ctx: &'c InferCtx<'a>,
    bounds: Vec<(EcoString, Vec<Type>)>,
}

impl MapReadChecker<'_, '_> {
    fn walk_map_bracket_reads(&mut self, expression: &Expression, is_write_target: bool) {
        let enclosing = self.bounds.len();
        if let Expression::Function { generics, .. } | Expression::ImplBlock { generics, .. } =
            expression
        {
            self.bounds.extend(generics.iter().map(|generic| {
                let resolved = generic
                    .resolved_bounds()
                    .map(|bounds| bounds.cloned().collect())
                    .unwrap_or_default();
                (generic.name.clone(), resolved)
            }));
        }
        if let Expression::ImplBlock { ty, .. } = expression
            && let Type::Nominal { id, params, .. } = ty
            && let Some(
                DefinitionBody::Struct {
                    generics: declared, ..
                }
                | DefinitionBody::Enum {
                    generics: declared, ..
                },
            ) = self.ctx.store.get_definition(id.as_str()).map(|d| &d.body)
        {
            for (declared, param) in declared.iter().zip(params) {
                if let Type::Parameter(name) = param {
                    let inherited = declared
                        .resolved_bounds()
                        .map(|bounds| bounds.cloned().collect())
                        .unwrap_or_default();
                    self.bounds.push((name.clone(), inherited));
                }
            }
        }
        match expression {
            Expression::Assignment {
                target,
                value,
                compound_operator,
                ..
            } => {
                self.walk_map_bracket_reads(target, compound_operator.is_none());
                self.walk_map_bracket_reads(value, false);
            }
            Expression::Paren { expression, .. } => {
                self.walk_map_bracket_reads(expression, is_write_target);
            }
            Expression::IndexedAccess {
                expression: collection,
                index,
                span,
                ..
            } => {
                if !is_write_target {
                    self.check_map_bracket_read(collection, *span);
                }
                self.walk_map_bracket_reads(collection, false);
                self.walk_map_bracket_reads(index, false);
            }
            _ => {
                expression.for_each_child(|child| {
                    self.walk_map_bracket_reads(child, false);
                });
            }
        }
        self.bounds.truncate(enclosing);
    }

    fn check_map_bracket_read(&self, collection: &Expression, span: Span) {
        let store = self.ctx.store;
        let collection_ty = self.ctx.unaliased_resolved(&collection.get_type());
        let Some((CompoundKind::Map, args)) = collection_ty.as_compound() else {
            return;
        };
        let Some(value_ty) = args.get(1) else {
            return;
        };
        if value_ty.is_error() || value_ty.is_variable() {
            return;
        }
        if store.unaliased(value_ty).into_type().is_map() {
            self.report_map_read(collection, span, value_ty, MapReadNoZeroCause::NilMap);
            return;
        }
        let from_package = self.ctx.cursor.package_id().to_string();
        let Err(no_zero) =
            zero::has_zero_in_scope(store, value_ty, &from_package, MapZero::Nil, &self.bounds)
        else {
            return;
        };
        let cause = match no_zero.reason {
            NoZeroReason::NilMap => MapReadNoZeroCause::ContainsNilMap(&no_zero.leaf_ty),
            _ => MapReadNoZeroCause::NoZero,
        };
        self.report_map_read(collection, span, value_ty, cause);
    }

    fn report_map_read(
        &self,
        collection: &Expression,
        span: Span,
        value_ty: &Type,
        cause: MapReadNoZeroCause<'_>,
    ) {
        let receiver = collection.root_identifier().unwrap_or("m");
        self.ctx.sink.push(diagnostics::infer::map_read_no_zero(
            value_ty, receiver, cause, span,
        ));
    }
}
