use syntax::ast::Expression;
use syntax::program::{Definition, DefinitionBody};

use crate::infer::core::context::InferCtx;

impl InferCtx<'_> {
    pub(super) fn copy_declared_struct(&self, mut expression: Expression) -> Expression {
        let Expression::Struct {
            name,
            name_span,
            generics,
            fields,
            ..
        } = &mut expression
        else {
            unreachable!()
        };
        let qualified_name = self.qualify_name(name);
        if let Some(Definition {
            name_span: definition_name_span,
            body:
                DefinitionBody::Struct {
                    generics: definition_generics,
                    fields: definition_fields,
                    ..
                },
            ..
        }) = self.store.get_definition(&qualified_name)
        {
            *name_span = definition_name_span.expect("struct definition has a name span");
            generics.clone_from(definition_generics);
            *fields = definition_fields.clone();
        }
        expression
    }

    pub(super) fn copy_declared_type_alias(&self, mut expression: Expression) -> Expression {
        let Expression::TypeAlias {
            name,
            generics,
            annotation,
            ty,
            ..
        } = &mut expression
        else {
            unreachable!()
        };
        let qualified_name = self.qualify_name(name);
        if let Some(Definition {
            ty: definition_ty,
            body:
                DefinitionBody::TypeAlias {
                    generics: definition_generics,
                    alias,
                    ..
                },
            ..
        }) = self.store.get_definition(&qualified_name)
        {
            generics.clone_from(definition_generics);
            *annotation = alias.annotation().clone();
            *ty = definition_ty.body.clone();
        }
        expression
    }
}
