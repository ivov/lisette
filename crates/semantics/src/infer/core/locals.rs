use rustc_hash::FxHashMap;
use syntax::ast::{BindingKind, Expression, Span};
use syntax::program::FileImport;
use syntax::program::PRELUDE_PACKAGE_ID;

use crate::infer::core::context::InferCtx;
use crate::input::loader;
use crate::model::facts::BindingOrigin;

impl InferCtx<'_> {
    pub(crate) fn check_binding_shadows_import(
        &mut self,
        name: &str,
        span: Span,
        in_typedef_file: bool,
    ) {
        if !in_typedef_file
            && name != PRELUDE_PACKAGE_ID
            && let Some(import_path) = self.imports.package_id(name)
        {
            self.sink.push(diagnostics::infer::name_shadows_import(
                name,
                loader::import_display_name(import_path),
                span,
            ));
        }
    }

    pub(crate) fn put_block_local_items_in_scope(&mut self, items: &mut [Expression]) {
        for item in items {
            match item {
                Expression::Const { .. } => self.put_block_local_const_in_scope(item),
                Expression::Function { .. } => self.put_block_local_fn_in_scope(item),
                _ => {}
            }
        }
    }

    fn put_block_local_const_in_scope(&mut self, item: &mut Expression) {
        let store = self.store;
        let Expression::Const {
            binding,
            identifier,
            identifier_span,
            annotation,
            expression,
            span,
            ..
        } = item
        else {
            return;
        };

        self.check_binding_shadows_import(
            identifier,
            *identifier_span,
            self.in_typedef_file(store),
        );

        let qualified_name = self.qualify_name(identifier);
        let is_duplicate = self.scopes.is_local_const(identifier)
            || self.is_const_name(store, qualified_name.as_str());
        if is_duplicate && !self.in_typedef_file(store) {
            self.sink.push(diagnostics::infer::duplicate_definition(
                "constant",
                identifier,
                *identifier_span,
            ));
            return;
        }

        let const_ty = self.without_diagnostics(|this| {
            if let Some(annotation) = annotation {
                this.declarer().convert_to_type(store, annotation, span)
            } else {
                expression
                    .value()
                    .and_then(|value| this.type_from_literal_expression(value))
                    .unwrap_or_else(|| this.new_type_var())
            }
        });

        let id = self.facts.add_binding(
            identifier.to_string(),
            *identifier_span,
            BindingKind::Const,
            BindingOrigin::Name {
                in_typedef_file: false,
                shorthand_field: false,
            },
            None,
        );
        *binding = Some(id);
        self.scopes
            .current_mut()
            .insert_const(identifier.to_string(), const_ty, id);
    }

    fn put_block_local_fn_in_scope(&mut self, item: &Expression) {
        let Expression::Function {
            name,
            generics,
            params,
            return_annotation,
            span,
            ..
        } = item
        else {
            return;
        };

        let store = self.store;
        let fn_ty = self.without_diagnostics(|this| {
            let mut generics = generics.clone();
            this.declarer().convert_function_signature(
                store,
                &mut generics,
                params,
                return_annotation,
                span,
            )
        });

        let scope = self.scopes.current_mut();
        scope.insert_value(name.to_string(), fn_ty);
    }

    pub(crate) fn check_definitions_shadow_imports(
        &mut self,
        items: &[Expression],
        imports: &[FileImport],
    ) {
        let store = self.store;
        let alias_to_path: FxHashMap<String, String> = imports
            .iter()
            .filter_map(|imp| {
                imp.effective_alias(&store.go_package_names)
                    .map(|alias| (alias, imp.name.to_string()))
            })
            .collect();

        for item in items {
            let (definition_name, name_span) = match item {
                Expression::Function {
                    name, name_span, ..
                } => (name.as_str(), *name_span),
                Expression::Struct {
                    name, name_span, ..
                } => (name.as_str(), *name_span),
                Expression::Enum {
                    name, name_span, ..
                } => (name.as_str(), *name_span),
                Expression::TypeAlias {
                    name, name_span, ..
                } => (name.as_str(), *name_span),
                Expression::Const {
                    identifier,
                    identifier_span,
                    ..
                } => (identifier.as_str(), *identifier_span),
                Expression::Interface {
                    name, name_span, ..
                } => (name.as_str(), *name_span),
                _ => continue,
            };

            if let Some(import_path) = alias_to_path.get(definition_name) {
                self.sink.push(diagnostics::infer::name_shadows_import(
                    definition_name,
                    loader::import_display_name(import_path),
                    name_span,
                ));
            }
        }
    }
}
