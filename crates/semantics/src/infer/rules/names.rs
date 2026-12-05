use diagnostics::LisetteDiagnostic;
use syntax::ast::{Span, StructKind};
use syntax::program::{Definition, DefinitionBody};
use syntax::types::{Type, TypeKind};

use crate::infer::core::context::InferCtx;

impl InferCtx<'_> {
    pub(crate) fn check_value_reference(
        &mut self,
        definition: Option<&Definition>,
        ty: &Type,
        name: &str,
        span: Span,
    ) {
        if self.is_callee_context()
            || self.is_dot_access_base()
            || self.is_assignment_target_context()
            || self.is_inside_rejected_go_builtin_args()
        {
            return;
        }
        if let Some(diagnostic) = definition
            .and_then(|definition| self.type_used_as_value_diagnostic(definition, name, span))
        {
            self.sink.push(diagnostic);
        }
        let phantom = uninferable_type_params(ty);
        if !phantom.is_empty() {
            self.sink
                .push(diagnostics::infer::uninferable_generic_reference(
                    name, &phantom, span,
                ));
        }
    }

    fn type_used_as_value_diagnostic(
        &self,
        definition: &Definition,
        name: &str,
        span: Span,
    ) -> Option<LisetteDiagnostic> {
        let kind = match &definition.body {
            DefinitionBody::Struct { fields, .. } => Some(fields.kind()),
            DefinitionBody::TypeAlias { .. } => {
                self.store.deep_struct_kind(definition.ty.unwrap_forall())
            }
            DefinitionBody::Enum { variants, .. } if self.is_whole_let_value() => {
                let unit_variant = variants
                    .iter()
                    .find(|variant| variant.fields.is_empty())
                    .map(|variant| variant.name.as_str());
                return Some(diagnostics::infer::let_binding_enum_type(
                    name,
                    unit_variant,
                    span,
                ));
            }
            DefinitionBody::Enum { .. } | DefinitionBody::Interface { .. } => None,
            _ => return None,
        };

        Some(match kind {
            Some(StructKind::Record) => diagnostics::infer::record_struct_value(name, span),
            Some(StructKind::Tuple) => diagnostics::infer::native_constructor_value(name, span),
            None => diagnostics::infer::type_used_as_value(name, span),
        })
    }
}

pub(crate) fn uninferable_type_params(ty: &Type) -> Vec<String> {
    let TypeKind::Forall { vars, body } = ty.kind() else {
        return Vec::new();
    };
    let TypeKind::Function(f) = body.as_ref().kind() else {
        return Vec::new();
    };
    vars.iter()
        .filter(|var| {
            let param = Type::parameter((**var).clone());
            let in_signature = f
                .params
                .iter()
                .any(|function_param| function_param.ty.contains_type(&param))
                || f.return_type.contains_type(&param);
            let is_bounded = f.bounds.iter().any(|bound| bound.param_name == **var);
            !in_signature && !is_bounded
        })
        .map(|var| var.to_string())
        .collect()
}
