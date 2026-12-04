use diagnostics::infer::MapReadNoZeroCause;
use syntax::types::CompoundKind;

use crate::infer::core::context::InferCtx;
use crate::infer::core::context::file_obligations::MapReadObligation;
use crate::task::EnvResolve;
use crate::types::zero::{self, MapZero, NoZeroReason};

pub(crate) fn check_map_bracket_reads(ctx: &InferCtx<'_>, reads: Vec<MapReadObligation>) {
    for read in reads {
        let collection = ctx.store.unaliased(&read.collection.resolve_in(&ctx.env));
        let Some((CompoundKind::Map, args)) = collection.as_compound() else {
            continue;
        };
        let Some(value_ty) = args.get(1) else {
            continue;
        };
        if value_ty.is_error() || value_ty.is_variable() {
            continue;
        }
        let bounds = read
            .bounds
            .into_iter()
            .map(|(name, bounds)| {
                (
                    name,
                    bounds
                        .into_iter()
                        .map(|ty| ty.resolve_in(&ctx.env))
                        .collect(),
                )
            })
            .collect::<Vec<_>>();
        let no_zero = zero::has_zero_in_scope(
            ctx.store,
            value_ty,
            ctx.cursor.package_id(),
            MapZero::Nil,
            &bounds,
        );
        let cause = if ctx.store.unaliased(value_ty).is_map() {
            MapReadNoZeroCause::NilMap
        } else if let Err(no_zero) = &no_zero {
            match no_zero.reason {
                NoZeroReason::NilMap => MapReadNoZeroCause::ContainsNilMap(&no_zero.leaf_ty),
                _ => MapReadNoZeroCause::NoZero,
            }
        } else {
            continue;
        };
        ctx.sink.push(diagnostics::infer::map_read_no_zero(
            value_ty,
            &read.receiver,
            cause,
            read.span,
        ));
    }
}
