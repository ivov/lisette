use ecow::EcoString;
use syntax::ast::{Expression, IdentifierResolution, Span};
use syntax::program::{
    DefinitionBody, DotAccessResolution, NativeTypeKind, PRELUDE_PREFIX, strip_prelude_prefix,
};
use syntax::types::{Type, unqualified_name};

use crate::infer::core::context::InferCtx;
use std::ptr;

impl InferCtx<'_> {
    pub(super) fn infer_dot_access_or_qualified_path(
        &mut self,
        expression: Box<Expression>,
        member: EcoString,
        span: Span,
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
                ty: Type::Error(
                    self.sink
                        .delay_error("a member of a failed import has no diagnostic"),
                ),
                span,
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
                self.sink.push(diagnostics::infer::parenthesized_qualifier(
                    &path,
                    &member,
                    expression.get_span(),
                ));
                return Expression::DotAccess {
                    id: self.fresh_expression_id(),
                    expression,
                    member,
                    ty: expected_ty.clone(),
                    span,
                    resolution: DotAccessResolution::Unresolved,
                };
            }
        }

        if let Some(resolved) = self.resolve_qualified_path(&expression, &member, span, expected_ty)
        {
            return resolved;
        }

        if let Some(root) = expression.root_identifier()
            && let Some(qualified_root) = self.lookup_qualified_name(store, root)
            && let Some(def) = store.get_definition(&qualified_root)
            && let DefinitionBody::TypeAlias { generics, .. } = &def.body
            && !generics.is_empty()
        {
            if qualified_root == "prelude.Ref" {
                self.sink.push(diagnostics::infer::ref_qualifier(
                    &member,
                    expression.get_span(),
                ));
            } else if let Some(native) = strip_prelude_prefix(&qualified_root)
                .filter(|name| NativeTypeKind::from_name(name).is_some())
            {
                let path = format!("{native}.{member}");
                self.sink
                    .push(if NativeTypeKind::from_constructor_path(&path).is_some() {
                        diagnostics::infer::native_constructor_value(&path, span)
                    } else {
                        diagnostics::infer::unknown_native_static(native, &member, span)
                    });
            } else {
                let target = store.unaliased(&def.ty).into_type();
                let type_name = if let Type::Nominal { id, .. } = &target {
                    unqualified_name(id).to_string()
                } else {
                    "the original type".to_string()
                };
                self.sink.push(diagnostics::infer::type_alias_as_qualifier(
                    root,
                    &type_name,
                    &member,
                    expression.get_span(),
                ));
            }
            return Expression::DotAccess {
                id: self.fresh_expression_id(),
                expression,
                member,
                ty: expected_ty.clone(),
                span,
                resolution: DotAccessResolution::Unresolved,
            };
        }

        self.infer_dot_access(expression, member, span, expected_ty)
    }

    fn resolve_qualified_path(
        &mut self,
        expression: &Expression,
        member: &EcoString,
        span: Span,
        expected_ty: &Type,
    ) -> Option<Expression> {
        let store = self.store;
        let root = expression.root_identifier()?;
        if self.imports.namespace(root).is_some() {
            return None;
        }
        let qualified_root = self.lookup_qualified_name(store, root)?;
        if store.get_interface(&qualified_root).is_some() {
            return None;
        }
        let base = expression.as_dotted_path()?;

        let direct = format!("{}.{}", base, member);
        let path = if self.lookup_type(store, &direct).is_some() {
            self.track_name_usage(store, &qualified_root, &span, root.len() as u32);
            direct
        } else {
            let resolved_id = self.nongeneric_alias_target(&qualified_root)?;
            if self.alias_member_is_enum_variant(&resolved_id, member) {
                return None;
            }
            let short_name = unqualified_name(&resolved_id);
            let mut candidates = Vec::with_capacity(2);
            if short_name != resolved_id {
                candidates.push(format!("{}.{}", short_name, member));
            }
            candidates.push(format!("{}.{}", resolved_id, member));
            candidates
                .into_iter()
                .find(|candidate| self.lookup_type(store, candidate).is_some())?
        };

        Some(self.infer_expression_kind(
            Expression::Identifier {
                id: self.fresh_expression_id(),
                value: path.into(),
                ty: Type::uninferred(),
                span,
                resolution: IdentifierResolution::Unresolved,
            },
            expected_ty,
            true,
        ))
    }

    fn nongeneric_alias_target(&self, qualified_root: &str) -> Option<String> {
        let store = self.store;
        let definition = store.get_definition(qualified_root)?;
        let DefinitionBody::TypeAlias { generics, .. } = &definition.body else {
            return None;
        };
        if !generics.is_empty() {
            return None;
        }
        match store.unaliased(&definition.ty).into_type() {
            Type::Nominal { id, params, .. }
                if params.is_empty() && id.as_str() != qualified_root =>
            {
                Some(id.to_string())
            }
            Type::Simple(kind) => Some(format!("{PRELUDE_PREFIX}{}", kind.leaf_name())),
            Type::Compound { kind, args, .. } if args.is_empty() => {
                Some(format!("{PRELUDE_PREFIX}{}", kind.leaf_name()))
            }
            _ => None,
        }
    }

    fn alias_member_is_enum_variant(&self, type_id: &str, member: &str) -> bool {
        let store = self.store;
        store
            .get_definition(type_id)
            .is_some_and(|definition| match &definition.body {
                DefinitionBody::Enum { variants, .. } => variants.contains_name(member),
                _ => false,
            })
    }
}
