use diagnostics::LisetteDiagnostic;
use diagnostics::infer;
use ecow::EcoString;
use syntax::ast::{Expression, OwnerName, Span};
use syntax::package_id::strip_prelude_prefix;
use syntax::resolution::{DotAccessResolution, NativeTypeKind};
use syntax::types::{ErrorReported, Symbol, Type, TypeKind, unqualified_name};

use crate::infer::core::context::InferCtx;
use crate::task::TypeOwner;
use std::ptr;

fn generic_alias_qualifier_error(
    owner: &TypeOwner,
    written: &str,
    member: &str,
    span: Span,
) -> Option<LisetteDiagnostic> {
    if !owner.is_generic_alias() {
        return None;
    }
    let type_name = match owner.ty.body.kind() {
        TypeKind::Nominal { id, .. } => unqualified_name(id).to_string(),
        _ => "the original type".to_string(),
    };
    Some(infer::type_alias_as_qualifier(
        written, &type_name, member, span,
    ))
}

impl InferCtx<'_> {
    pub(super) fn report_generic_alias_qualifier(
        &mut self,
        path: &str,
        span: Span,
    ) -> Option<ErrorReported> {
        let (owner, owner_path, member) = self.resolve_qualifier_owner(self.store, path)?;
        let owner_span = Span::new(span.file_id, span.byte_offset, owner_path.len() as u32);
        let diagnostic = generic_alias_qualifier_error(&owner, owner_path, member, owner_span)?;
        Some(self.sink.report(diagnostic))
    }

    pub(super) fn infer_dot_access_or_qualified_path(
        &mut self,
        expression: Box<Expression>,
        member: EcoString,
        span: Span,
        member_span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let store = self.store;
        if let Expression::Identifier { value, .. } = expression.unwrap_parens()
            && self.imports.is_failed(value)
            && self.scopes.lookup_binding_id(value).is_none()
        {
            return Expression::DotAccess {
                id: self.fresh_expression_id(),
                expression,
                member,
                ty: Type::error(
                    self.sink
                        .delay_error("a member of a failed import has no diagnostic"),
                ),
                span,
                member_span,
                resolution: DotAccessResolution::Unresolved,
            };
        }
        {
            let mut inner = &*expression;
            while let Expression::Paren { expression: e, .. } = inner {
                inner = e;
            }
            if !ptr::eq(inner, &*expression)
                && let Some(path) = inner.as_dotted_path()
                && inner.root_identifier().is_some_and(|root| {
                    self.scopes.lookup_binding_id(root).is_none()
                        && (self.lookup_qualified_name(store, root).is_some()
                            || self.imports.namespace(root).is_some())
                })
            {
                let reported = self.sink.report(infer::parenthesized_qualifier(
                    &path,
                    &member,
                    expression.get_span(),
                ));
                return Expression::DotAccess {
                    id: self.fresh_expression_id(),
                    expression,
                    member,
                    ty: Type::error(reported),
                    span,
                    member_span,
                    resolution: DotAccessResolution::Unresolved,
                };
            }
        }

        if let Some(diagnostic) = self.type_qualifier_error(&expression, &member, span) {
            return Expression::DotAccess {
                id: self.fresh_expression_id(),
                expression,
                member,
                ty: Type::error(self.sink.report(diagnostic)),
                span,
                member_span,
                resolution: DotAccessResolution::Unresolved,
            };
        }

        self.infer_dot_access(expression, member, span, member_span, expected_ty)
    }

    fn type_qualifier_error(
        &self,
        expression: &Expression,
        member: &str,
        span: Span,
    ) -> Option<LisetteDiagnostic> {
        let store = self.store;
        let owner = self.resolve_type_owner(store, expression)?;
        let written = owner.written.symbol();
        if written == "prelude.Ref" {
            return Some(infer::ref_qualifier(member, expression.get_span()));
        }
        if let Some((native, kind)) = strip_prelude_prefix(written)
            .and_then(|name| Some((name, NativeTypeKind::from_name(name)?)))
        {
            if self.type_has_member(&owner.target, member) {
                return None;
            }
            return Some(if kind.constructs(member) {
                infer::native_constructor_value(&format!("{native}.{member}"), span)
            } else {
                infer::unknown_native_static(native, member, span)
            });
        }
        if !owner.is_generic_alias() {
            return None;
        }
        let written = expression.as_dotted_path().unwrap_or_default();
        generic_alias_qualifier_error(&owner, &written, member, expression.get_span())
    }

    pub(crate) fn constrain_to_owner(&mut self, owner: &TypeOwner, ty: &Type, span: Span) -> Type {
        if !matches!(owner.written, OwnerName::Alias(_)) {
            return ty.clone();
        }
        let (owner_ty, _) = self.instantiate(&owner.ty);
        self.unify(&owner_ty, ty, &span);
        owner_ty
    }

    fn type_has_member(&self, owner: &Symbol, member: &str) -> bool {
        let store = self.store;
        store.get_definition(&owner.with_segment(member)).is_some()
            || store.get_method(owner, member).is_some()
    }
}
