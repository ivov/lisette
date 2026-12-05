use syntax::ast::{Expression, Literal, Span, UnaryOperator};
use syntax::program::CallOperation;
use syntax::types::{SimpleKind, Type, TypeKind};

use crate::inspect::walk::{ClaimKind, FileVisitState};
use crate::model::store::{ClosedDomain, ClosedMember, DomainValue, Store};

pub(crate) fn check(expression: &Expression, state: &mut FileVisitState) {
    match expression {
        Expression::Literal {
            literal, ty, span, ..
        } => {
            let Some(domain) = closed_domain_of(ty, state.store) else {
                return;
            };
            if state.is_claimed(ClaimKind::OutOfDomain, span) {
                return;
            }
            let Some(value) = DomainValue::from_literal(literal, domain.base()) else {
                return;
            };
            if !is_member(&domain, &value) {
                report_out_of_domain(*span, &domain, state);
            }
        }

        Expression::Unary {
            operator: UnaryOperator::Negative,
            expression: inner,
            ty,
            span,
            ..
        } => {
            let Some(domain) = closed_domain_of(ty, state.store) else {
                return;
            };
            let Some((value, magnitude_span)) = negative_value(inner, domain.base()) else {
                return;
            };
            state.claim(ClaimKind::OutOfDomain, magnitude_span);
            if !is_member(&domain, &value) {
                report_out_of_domain(*span, &domain, state);
            }
        }

        Expression::Call { args, ty, .. }
            if matches!(
                state.facts.selections().call_operation(expression),
                Some(CallOperation::TupleStructConstructor { .. })
            ) =>
        {
            let Some(domain) = closed_domain_of(ty, state.store) else {
                return;
            };
            let Some((value, span)) = args
                .first()
                .and_then(|arg| constructor_arg_value(arg, domain.base()))
            else {
                return;
            };
            if !is_member(&domain, &value) {
                report_out_of_domain(span, &domain, state);
            }
        }

        _ => {}
    }
}

fn closed_domain_of(ty: &Type, store: &Store) -> Option<ClosedDomain> {
    let TypeKind::Nominal { id, .. } = ty.kind() else {
        return None;
    };
    store.closed_domain(id.as_str())
}

fn negative_value(inner: &Expression, base: SimpleKind) -> Option<(DomainValue, Span)> {
    let Expression::Literal { literal, span, .. } = inner.unwrap_parens() else {
        return None;
    };
    Some((negate_literal(literal, base)?, *span))
}

fn constructor_arg_value(expression: &Expression, base: SimpleKind) -> Option<(DomainValue, Span)> {
    match expression.unwrap_parens() {
        Expression::Literal { literal, span, .. } => {
            Some((DomainValue::from_literal(literal, base)?, *span))
        }
        Expression::Unary {
            operator: UnaryOperator::Negative,
            expression: inner,
            span,
            ..
        } => {
            let Expression::Literal { literal, .. } = inner.unwrap_parens() else {
                return None;
            };
            Some((negate_literal(literal, base)?, *span))
        }
        _ => None,
    }
}

fn negate_literal(literal: &Literal, base: SimpleKind) -> Option<DomainValue> {
    match literal {
        Literal::Integer { value, .. } if base.is_signed_int() => {
            Some(DomainValue::Int(-(*value as i128)))
        }
        _ => None,
    }
}

fn is_member(domain: &ClosedDomain, value: &DomainValue) -> bool {
    domain
        .members()
        .iter()
        .any(|member| member.value(domain.base()) == *value)
}

fn report_out_of_domain(span: Span, domain: &ClosedDomain, state: &FileVisitState) {
    state.sink.push(diagnostics::lint::out_of_domain_value(
        &span,
        domain.type_display(),
        &render_valid_members(domain),
    ));
}

fn render_member(member: &ClosedMember, base: SimpleKind) -> String {
    match (member.literal(), member.value(base)) {
        (Literal::Char(text), _) => format!("'{text}'"),
        (_, DomainValue::Int(value)) => value.to_string(),
        (_, DomainValue::Str(value)) => format!("\"{value}\""),
    }
}

fn render_valid_members(domain: &ClosedDomain) -> String {
    if domain.members().len() >= 2 && is_contiguous_integer_domain(domain) {
        let first = &domain.members()[0];
        let last = &domain.members()[domain.members().len() - 1];
        return format!(
            "{}={} ..= {}={}",
            first.display_name(),
            render_member(first, domain.base()),
            last.display_name(),
            render_member(last, domain.base()),
        );
    }

    domain
        .members()
        .iter()
        .map(|member| {
            format!(
                "{}={}",
                member.display_name(),
                render_member(member, domain.base())
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn is_contiguous_integer_domain(domain: &ClosedDomain) -> bool {
    let mut previous: Option<i128> = None;
    for member in domain.members() {
        let DomainValue::Int(value) = member.value(domain.base()) else {
            return false;
        };
        if previous.is_some_and(|p| value != p + 1) {
            return false;
        }
        previous = Some(value);
    }
    previous.is_some()
}
